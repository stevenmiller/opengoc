// SPDX-License-Identifier: GPL-3.0-or-later
//! editor: map editor (preview), for viewing and editing cities (docs/map_editor.md).
//!
//!     cargo run --release -p editor -- [--game-exe <file> | --game-dir <folder>] [<city>] [--png out.png [--ui [--at X,Y] [--street]]] [--grid] [--roads] [--river] [--territory] [--hq]
//!
//! `<city>` is a save / scenario / tutorial file (a path or a name in the install's save folders, as
//! `game.exe --save`) or `new:<seed>` for a fresh city from the generator
//! (`new:<seed>:cols=..:rows=..:rail=..:station=..:river=..` chooses its tram avenues, railway and river,
//! docs/map_editor.md section 20; in the window: L on the list's new-city row). Without one the window opens on a list
//! of the install's files. `--png` renders the whole map (City Plan picture with a one-block border) to a PNG and
//! exits without a window; with `--ui` it renders the editor window's picture instead (`--at X,Y`: the info panel
//! of that tile).
//!
//! Edits (phase 2, a saved game / scenario / tutorial only; docs/map_editor.md §3): N renames the street of the
//! pinned (else hovered) tile's block row (Tab: its column instead), W then a click on another building swaps the
//! two buildings' looks (a multi-tile building swaps with another whole one), L clears a one-tile business to a
//! lot, B then a click on a one-tile building builds one like it on the picked lot, M moves the HQ of the gang that
//! owns the picked HQ building there, O opens / closes and F puts up for sale / takes off sale a gang's business, K makes the block a park, U splits the picked lot group into parks, Shift+U merges the blocks from the pinned tile to the pointed one into a lot group, P / Shift+P
//! change the owner / controller, X removes the picked building (its tiles become lots, as the original after a
//! bombing; people in it stay where they stand), Shift+X every building of its block, Shift+K sells the gang's lots of the
//! block (as the week end sells a lot put up for sale), Ctrl+Z / Ctrl+Y undo / redo, Ctrl+S saves as (default `Edited Cities\<file>` next to
//! editor.exe; never into the game install). The same edits on the command line, applied in order before
//! `--png`: `--rename h|v:<index>:<name>`, `--swap X,Y:X2,Y2`, `--lot X,Y`, `--build X,Y:TX,TY`, `--multi X,Y:X2,Y2`, `--move-hq G:X,Y`, `--new-hq G:X,Y[:lt]`, `--owner G:X,Y`, `--controller G:X,Y` (G or - for nobody), `--park X,Y:TX,TY`, `--split-lot X,Y:TX,TY`, `--merge-lot X,Y:X2,Y2:TX,TY` (`--lot-template <file>` before it: the template group's file), `--remove X,Y`, `--clear-block X,Y`, `--sell-lots X,Y`, `--open X,Y`, `--close X,Y`, `--sell X,Y`, `--unsell X,Y`, `--undo`, `--redo`, `--save-as <path>`.
//!
//! Keys in the map: arrows pan, right-drag pans, + / - (or PgUp / PgDn, or the mouse wheel) zoom, Home fits the city, G block grid,
//! R roads, V river, T gang territory, H gang HQs, S the game's street view at the tile (S / Esc back), Esc back to the list. The mouse shows the tile under it in the info panel;
//! a left click pins that tile (click again or Space to unpin).
//!
//! `--health-survey [--lot-template <file>]`: one place in the city per edit where the edit is done (src/health.rs,
//! tests/health.rs); nothing is written.
//!
//! `--keys "<script>" --png out.png [--dump]`: the window's keys and mouse without a window (src/script.rs; the
//! state and the panel's text with `--dump`), for tests (tests/keys.rs).
//!
//! The game's own drawing code is reused, not copied: the modules below are the game crate's source files,
//! compiled into this binary by path (the game crate is a binary only). Only the City Plan, the info panel and
//! the loaders are used; the rest comes along because those modules refer to it.

#![allow(dead_code, unused_imports, clippy::all)]

// A unit-test build of this binary (`cargo test --bins`, `--workspace`) is empty on purpose. The editor has no
// unit tests of its own (its tests are the integration tests in `tests/`, which run the binary), and the game
// modules included below carry test modules that need the game crate's own test helpers and fixtures. They are
// run, once, by the game crate. Without this the editor's test build fails to compile.
#![cfg(not(test))]

#[path = "../../game/src/crt.rs"]
mod crt;
#[path = "../../game/src/edition.rs"]
#[allow(dead_code)]
mod edition;
#[path = "../../game/src/fixes.rs"]
mod fixes;
#[path = "../../game/src/gameover.rs"]
mod gameover;
#[path = "../../game/src/gang_colour.rs"]
mod gang_colour;
#[path = "../../game/src/gfx.rs"]
mod gfx;
#[path = "../../game/src/placeholder_trace.rs"]
mod placeholder_trace;
#[path = "../../game/src/hof.rs"]
mod hof;
#[path = "../../game/src/info.rs"]
mod info;
#[path = "../../game/src/msgbox.rs"]
mod msgbox;
#[path = "../../game/src/names.rs"]
mod names;
#[path = "../../game/src/org_art.rs"]
mod org_art;
#[path = "../../game/src/overlays.rs"]
mod overlays;
#[path = "../../game/src/landmarks.rs"]
mod landmarks;
#[path = "../../game/src/plan.rs"]
mod plan;
#[path = "../../game/src/portrait.rs"]
mod portrait;
#[path = "../../game/src/rooftop.rs"]
mod rooftop;
#[path = "../../game/src/session.rs"]
mod session;

// The editor shares the loader, but never opens a player's incident book.
mod incident {
    #[derive(Clone)]
    pub(crate) struct Journal;

    impl crate::session::Session {
        pub(crate) fn start_book(&mut self, _: Option<&[u8]>) {}
        pub(crate) fn observe<R>(&mut self, _: bool, run: impl FnOnce(&mut Self) -> R) -> R { run(self) }
    }
}

/// session.rs's GU35 snapshot (`Session::record_refusals`, called from `end_week`) names the game's clipboard lists.
/// The editor never ends a week; this stand-in only lets the shared file compile and returns empty lists.
mod organiser {
    // The editor never runs accountant orders.
    pub fn finish_survey(_: &mut sim::world::World, _: sim::block_survey::Visit) {}
    pub mod clipboard {
        pub fn build_lists(_: &sim::world::World, _: usize) -> Vec<Vec<sim::order_issue::Target>> {
            vec![Vec::new(); 64]
        }
    }
}
#[path = "../../game/src/session_city.rs"]
mod session_city;
#[path = "../../game/src/session_launch.rs"]
mod session_launch;
#[path = "../../game/src/setup.rs"]
mod setup;
#[path = "../../game/src/shopfront.rs"]
mod shopfront;
#[path = "../../game/src/street.rs"]
mod street;
#[path = "../../game/src/street_balloons.rs"]
mod street_balloons;
#[path = "../../game/src/street_draw.rs"]
mod street_draw;
#[path = "../../game/src/street_orders.rs"]
mod street_orders;
#[path = "../../game/src/street_ui.rs"]
mod street_ui;
#[path = "../../game/src/uiscale.rs"]
mod uiscale;
#[path = "../../game/src/windrag.rs"]
mod windrag;
#[path = "../../game/src/winframe.rs"]
mod winframe;

mod blocks;
mod edit;
mod guard;
mod health;
mod hq;
mod owner;
mod remove;
mod inspect;
mod layout_panel;
mod scenario;
mod script;
mod station_restore;
mod source;
mod view;

use formats::GameDir;
use gfx::{Art, Frame};
use source::{City, Source};
use view::{Camera, TileMasks, Toggles};

pub const TITLE: &str = "OpenGOC Map Editor (preview)";

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("editor: {msg}");
    std::process::exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    edition::Edition::from_args(&args).unwrap_or_else(|e| fail(e));
    let g = GameDir::locate(&args).unwrap_or_else(|e| fail(e));
    // the replacement art pack, as the game takes it from the environment (game main.rs `asset_source`):
    // `OPENGOC_ASSET_PACK` = the pack folder, `OPENGOC_ASSET_MODE=packonly` = only the pack's pictures (strict), else
    // the install fills the gaps. The game's independent mode (no install) is not offered: the editor edits the
    // install's cities. Without the variable the editor draws the install's art, as before (health check 2026-12-20).
    let g = match std::env::var_os("OPENGOC_ASSET_PACK").filter(|p| !p.is_empty()) {
        Some(pack) => g.with_pack(pack, std::env::var("OPENGOC_ASSET_MODE").is_ok_and(|m| m.eq_ignore_ascii_case("packonly"))),
        None => g,
    };
    // run 82 j (Fan large city step 7): the map editor is a Fan edition tool, so it opens a Fan V2 save (a Huge
    // city) the way the Fan edition's loader does (`session::legacy_refuses`); nothing else of the editor reads it
    #[cfg(feature = "fan-edition")]
    edition::set_running(edition::Edition::Fan);
    let art = Art::load(&g).unwrap_or_else(|e| fail(e));
    let flag = |n: &str| args.iter().any(|a| a == n);
    let value = |n: &str| args.windows(2).find(|w| w[0] == n).map(|w| w[1].clone());
    // the city: the first argument that is neither a switch nor a switch's value
    let takes_value = ["--game-dir", "--game-exe", "--png", "--at", "--keys", "--rename", "--swap", "--lot", "--build", "--park", "--split-lot", "--merge-lot", "--lot-template", "--remove", "--clear-block", "--sell-lots", "--multi", "--move-hq", "--new-hq", "--owner", "--controller", "--open", "--close", "--sell", "--unsell", "--save-as", "--export-scenario", "--title", "--description", "--file"];
    let mut city_arg = None;
    let mut i = 0;
    while i < args.len() {
        if takes_value.contains(&args[i].as_str()) {
            i += 2;
            continue;
        }
        if !args[i].starts_with("--") && city_arg.is_none() {
            city_arg = Some(args[i].clone());
        }
        i += 1;
    }
    let toggles = Toggles { grid: flag("--grid"), roads: flag("--roads"), river: flag("--river"), territory: flag("--territory"), hq: flag("--hq") };
    let edits = args.iter().any(|a| matches!(a.as_str(), "--rename" | "--swap" | "--lot" | "--build" | "--park" | "--split-lot" | "--merge-lot" | "--remove" | "--clear-block" | "--sell-lots" | "--multi" | "--move-hq" | "--new-hq" | "--owner" | "--controller" | "--open" | "--close" | "--sell" | "--unsell" | "--undo" | "--redo" | "--save-as" | "--export-scenario"));
    if flag("--clear-survey") {
        // every building block of the city: clear it, sell the gang's lots, make it a park (docs/map_editor.md §11)
        let src = Source::parse(&city_arg.unwrap_or_else(|| fail("--clear-survey needs a city")));
        let city = source::open(&g, &src).unwrap_or_else(|e| fail(e));
        let core = city.core.as_ref().unwrap_or_else(|| fail("--clear-survey needs a file (saved game, scenario or tutorial)"));
        println!("{}", remove::survey(&g, core));
        return;
    }
    if flag("--health-survey") {
        // one place per edit where the edit is done (editor health check, docs/map_editor.md section 21; src/health.rs)
        let src = Source::parse(&city_arg.unwrap_or_else(|| fail("--health-survey needs a city")));
        let mut city = source::open(&g, &src).unwrap_or_else(|e| fail(e));
        let template = value("--lot-template").map(std::path::PathBuf::from);
        println!("{}", health::survey(&g, &mut city, template.as_deref()));
        return;
    }
    if let Some(script) = value("--keys") {
        // the scripted input: the window's own event handling, headless (src/script.rs); never opens a window
        run_script(&g, &art, city_arg.map(|s| Source::parse(&s)), toggles, &args, &script);
        return;
    }
    if edits && value("--png").is_none() {
        let src = Source::parse(&city_arg.unwrap_or_else(|| fail("the edits need a city (a saved game, scenario or tutorial)")));
        let mut city = source::open(&g, &src).unwrap_or_else(|e| fail(e));
        run_edits(&g, &mut city, &args);
        return;
    }
    if let Some(out) = value("--png") {
        let src = Source::parse(&city_arg.unwrap_or_else(|| fail("--png needs a city (a file or new:<seed>)")));
        let mut city = source::open(&g, &src).unwrap_or_else(|e| fail(e));
        run_edits(&g, &mut city, &args);
        // `--ui [--at X,Y]`: the editor window's picture (map, info panel of tile X,Y) instead of the whole map
        let f = if flag("--ui") {
            let mut e = Editor::new(&g, &art, city, toggles);
            e.pinned = value("--at").and_then(|s| s.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))));
            if flag("--street") {
                e.toggle_street();
            }
            let mut f = Frame::new(W, H);
            e.draw(&mut f, &art);
            title_bar(&mut f, &art, &e.title());
            f
        } else {
            render_whole(&art, &city, toggles)
        };
        let label = String::new();
        std::fs::write(&out, platform::png::encode(&f.px, f.w as usize, f.h as usize)).unwrap_or_else(|e| fail(format!("{out}: {e}")));
        println!("{out}: {} x {}{label}", f.w, f.h);
        return;
    }
    run_window(&g, &art, city_arg.map(|s| Source::parse(&s)), toggles);
}

/// The command-line edits, in the order given (the window's edit path: `edit::Edit::run`, `City::undo` / `redo` /
/// `save_as`). Stops the program on the first refused edit.
fn run_edits(g: &GameDir, city: &mut City, args: &[String]) {
    let mut lot_template: Option<std::path::PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args.get(i + 1).map(String::as_str).unwrap_or("");
        let done = match args[i].as_str() {
            "--rename" => edit::Edit::parse_rename(arg).and_then(|e| e.run(city, g)),
            "--swap" => edit::Edit::parse_swap(arg).and_then(|e| e.run(city, g)),
            "--lot" => edit::Edit::parse_lot(arg).and_then(|e| e.run(city, g)),
            "--build" => edit::Edit::parse_build(arg).and_then(|e| e.run(city, g)),
            "--park" => edit::Edit::parse_park(arg).and_then(|e| e.run(city, g)),
            "--split-lot" => edit::Edit::parse_split_lot(arg).and_then(|e| e.run(city, g)),
            "--lot-template" => {
                lot_template = Some(std::path::PathBuf::from(arg));
                Ok(format!("lot template file {arg}"))
            }
            "--merge-lot" => edit::Edit::parse_merge_lot(arg, lot_template.clone()).and_then(|e| e.run(city, g)),
            "--remove" => remove::parse("--remove", arg).and_then(|at| edit::Edit::Remove { at }.run(city, g)),
            "--clear-block" => remove::parse("--clear-block", arg).and_then(|at| edit::Edit::ClearBlock { at }.run(city, g)),
            "--sell-lots" => remove::parse("--sell-lots", arg).and_then(|at| edit::Edit::SellLots { at }.run(city, g)),
            "--multi" => edit::Edit::parse_multi(arg).and_then(|e| e.run(city, g)),
            "--move-hq" => edit::Edit::parse_move_hq(arg).and_then(|e| e.run(city, g)),
            "--new-hq" => edit::Edit::parse_new_hq(arg).and_then(|e| e.run(city, g)),
            o @ ("--owner" | "--controller") => owner::parse(o, arg).and_then(|(to, at)| edit::Edit::Owner { at, to, run: o == "--controller" }.run(city, g)),
            o @ ("--open" | "--close" | "--sell" | "--unsell") => edit::Edit::parse_state(o, arg).and_then(|e| e.run(city, g)),
            "--undo" => city.undo(g).map(|u| if u { "undone".to_string() } else { "nothing to undo".to_string() }),
            "--redo" => city.redo(g).map(|r| if r { "redone".to_string() } else { "nothing to redo".to_string() }),
            "--save-as" => city.save_as(g, std::path::Path::new(arg)).map(|p| format!("saved {}\n{}", p.display(), edit::play_note(&p))),
            // `--export-scenario <folder> [--title T] [--description D] [--file NAME.dat]`
            "--export-scenario" => {
                let value = |n: &str| args.windows(2).find(|w| w[0] == n).map(|w| w[1].clone());
                let mut e = city.default_entry();
                if let Some(t) = value("--title") {
                    e.title = t;
                }
                if let Some(d) = value("--description") {
                    e.description = d;
                }
                if let Some(f) = value("--file") {
                    e.file = f;
                }
                city.export_scenario(g, std::path::Path::new(arg), &e).map(|x| format!("exported {}\nlist {}\n{}", x.dat.display(), x.list.display(), x.readme.display()))
            }
            _ => {
                i += 1;
                continue;
            }
        };
        match done {
            Ok(m) => println!("{m}"),
            Err(e) => fail(e),
        }
        i += 1;
    }
    if city.dirty() {
        println!("(edits not saved: add --save-as <path>)");
    }
}

/// The whole map at zoom 1 with the editor overlays (`--png`).
pub fn render_whole(art: &Art, city: &City, t: Toggles) -> Frame {
    let (pic, border) = view::plan_picture(art, city, t);
    let mut out = Frame::new(pic.w, pic.h);
    let cam = Camera { sx: -border as f32, sy: -border as f32, zoom: 1.0 };
    let masks = TileMasks::new(city);
    view::draw_map(&mut out, (0, 0, pic.w, pic.h), &pic, border, &cam, t, &masks);
    if t.hq {
        view::draw_hqs(&mut out, (0, 0, pic.w, pic.h), &cam, &view::hqs(city));
    }
    out
}

const W: i32 = 1024;
const H: i32 = 768;
const TOP: i32 = 20;
const PANEL: i32 = 280;
const INK: u32 = 0xE8E8E8;
const DIM: u32 = 0x909090;

/// Window pixels -> frame pixels: the real window scales the frame into its client area; the headless scripted input
/// (`--keys`, src/script.rs) works at frame size.
pub trait Screen {
    fn to_frame(&self, x: i32, y: i32) -> (i32, i32);
}

#[cfg(windows)]
impl Screen for platform::win32::Window {
    fn to_frame(&self, x: i32, y: i32) -> (i32, i32) {
        platform::win32::Window::to_frame(self, x, y)
    }
}

/// The headless screen: window pixels are frame pixels.
pub struct Headless;

impl Screen for Headless {
    fn to_frame(&self, x: i32, y: i32) -> (i32, i32) {
        (x, y)
    }
}

/// What the window shows and does: the file list or an open city. The window loop (`run_window`) and the scripted
/// input (`run_script`) both feed the platform events through [`App::event`].
struct App {
    picker: Picker,
    ed: Option<Editor>,
    pending: Option<Source>,
    error: Option<String>,
    toggles: Toggles,
    quit: bool,
}

impl App {
    fn new(g: &GameDir, start: Option<Source>, toggles: Toggles) -> App {
        App { picker: Picker::new(g), ed: None, pending: start, error: None, toggles, quit: false }
    }

    /// Opens the city chosen in the list (or given at the start); builds the layout panel preview after a change.
    fn load(&mut self, g: &GameDir, art: &Art) {
        if let Some(p) = self.picker.panel.as_mut().filter(|p| p.dirty) {
            p.build(g, art);
        }
        if let Some(src) = self.pending.take() {
            match source::open(g, &src) {
                Ok(c) => {
                    self.ed = Some(Editor::new(g, art, c, self.toggles));
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
    }

    #[cfg(windows)]
    fn event(&mut self, art: &Art, ev: platform::win32::Event, scr: &dyn Screen) {
        use platform::win32::Event;
        match (&mut self.ed, ev) {
            (_, Event::Closed) => self.quit = true,
            (Some(e), Event::CloseRequested) => self.quit |= e.close_request(),
            (None, Event::CloseRequested) => self.quit = true,
            (Some(e), ev) => match e.event(art, ev, scr) {
                Some(Action::Back) => self.ed = None,
                _ => {}
            },
            (None, Event::Key(0x1B)) if self.picker.panel.is_none() => self.quit = true,
            (None, ev) => {
                if let Some(src) = self.picker.event(ev, scr) {
                    self.pending = Some(src);
                }
            }
        }
    }

    fn title(&self) -> String {
        self.ed.as_ref().map_or_else(|| TITLE.to_string(), Editor::title)
    }

    fn draw(&mut self, f: &mut Frame, art: &Art) {
        let title = self.title();
        match &mut self.ed {
            Some(e) => e.draw(f, art),
            None => self.picker.draw(f, art, self.error.as_deref()),
        }
        title_bar(f, art, &title);
    }

    /// The state for the scripted-input tests (`--keys ... --dump`): one `name: value` per line, then the panel's
    /// text lines (`panel: RRGGBB x y width | text`).
    fn dump(&self, art: &Art) -> String {
        let mut s = String::new();
        let screen = if self.quit {
            "quit"
        } else if self.ed.is_some() {
            "editor"
        } else {
            "list"
        };
        s += &format!("screen: {screen}\ntitle: {}\n", self.title());
        match &self.ed {
            Some(e) => s += &e.dump(art),
            None => {
                s += &format!("list: sel {} of {}\n", self.picker.sel, self.picker.rows());
                s += &format!("new city: seed {} layout {}\n", self.picker.seed, if self.picker.edit.is_empty() { "the seed's" } else { "edited" });
                if let Some(p) = &self.picker.panel {
                    s += &format!("layout sel: {} of {}\nlayout spec: {}\nlayout refused: {}\n", p.sel, p.slots().len(), p.spec(), p.report.refused.join("; "));
                    for (ink, x, y, t) in &self.picker.log {
                        s += &format!("layout: {ink:06X} {x} {y} | {t}\n");
                    }
                }
                if let Some(e) = &self.error {
                    s += &format!("error: {e}\n");
                }
            }
        }
        s
    }
}

#[cfg(windows)]
fn run_window(g: &GameDir, art: &Art, start: Option<Source>, toggles: Toggles) {
    use platform::win32::Window;
    let win = Window::create(TITLE, W as u32, H as u32, 1, false).unwrap_or_else(|e| fail(e));
    win.set_title(TITLE);
    win.enable_wheel();
    win.ask_before_close();
    let mut shown_title = TITLE.to_string();
    let mut app = App::new(g, start, toggles);
    while win.is_open() {
        if let Some(src) = &app.pending {
            let mut f = Frame::new(W, H);
            f.ctext(&art.font, INK, 20, 40, &format!("Loading {} ...", src.label()));
            win.present(f.px, W as u32, H as u32);
            app.load(g, art);
        } else if app.picker.panel.as_ref().is_some_and(|p| p.dirty) {
            app.load(g, art);
        }
        for ev in win.poll_events(false) {
            app.event(art, ev, &win);
            if app.quit {
                break;
            }
        }
        if app.quit {
            break;
        }
        let title = app.title();
        if title != shown_title {
            win.set_title(&title);
            shown_title = title;
        }
        let mut f = Frame::new(W, H);
        app.draw(&mut f, art);
        win.present(f.px, W as u32, H as u32);
        platform::win32::sleep_ms(15);
    }
}

#[cfg(not(windows))]
fn run_window(_: &GameDir, _: &Art, _: Option<Source>, _: Toggles) {
    fail("the window needs Windows; use --png")
}

/// `--keys "<script>"`: the window's event handling without a window (src/script.rs has the script language). The
/// city (with the command-line edits applied first) opens in the editor, else the file list shows; each script step
/// is one batch of platform events followed by one drawn frame, as the window loop polls and draws. Then `--png`
/// writes the window's picture and `--dump` prints the state and the panel's text.
#[cfg(windows)]
fn run_script(g: &GameDir, art: &Art, start: Option<Source>, toggles: Toggles, args: &[String], script: &str) {
    let flag = |n: &str| args.iter().any(|a| a == n);
    let value = |n: &str| args.windows(2).find(|w| w[0] == n).map(|w| w[1].clone());
    let steps = script::parse(script).unwrap_or_else(|e| fail(format!("--keys: {e}")));
    let mut app = App::new(g, None, toggles);
    if let Some(src) = start {
        let mut city = source::open(g, &src).unwrap_or_else(|e| fail(e));
        run_edits(g, &mut city, args);
        let mut e = Editor::new(g, art, city, toggles);
        e.pinned = value("--at").and_then(|s| s.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))));
        if flag("--street") {
            e.toggle_street();
        }
        app.ed = Some(e);
    }
    app.load(g, art);
    let mut f = Frame::new(W, H);
    app.draw(&mut f, art);
    for (n, step) in steps.iter().enumerate() {
        if app.quit {
            break;
        }
        let evs = script::events(step, app.ed.as_ref()).unwrap_or_else(|e| fail(format!("--keys step {} ({step:?}): {e}", n + 1)));
        for ev in evs {
            app.event(art, ev, &Headless);
            if app.quit {
                break;
            }
        }
        app.load(g, art);
        f = Frame::new(W, H);
        app.draw(&mut f, art);
    }
    if let Some(out) = value("--png") {
        std::fs::write(&out, platform::png::encode(&f.px, f.w as usize, f.h as usize)).unwrap_or_else(|e| fail(format!("{out}: {e}")));
        println!("{out}: {} x {}", f.w, f.h);
    }
    if flag("--dump") {
        print!("{}", app.dump(art));
    }
}

#[cfg(not(windows))]
fn run_script(_: &GameDir, _: &Art, _: Option<Source>, _: Toggles, _: &[String], _: &str) {
    fail("--keys uses the Windows event types; run it on Windows")
}

fn title_bar(f: &mut Frame, art: &Art, title: &str) {
    f.fill(0, 0, W, TOP, 0x202830);
    f.ctext(&art.font, INK, 6, 4, title);
}

enum Action {
    Back,
}

/// The start list: a new city with a seed, then every file of the install's save folders.
struct Picker {
    files: Vec<(String, String)>,
    seed: u32,
    /// The new city's chosen layout (docs/map_editor.md section 20) and its panel (key L on the new-city row).
    edit: sim::new_city::LayoutEdit,
    panel: Option<layout_panel::LayoutPanel>,
    /// The layout panel's text lines of the last drawn frame (colour, x, y, text), for `--dump`.
    log: Vec<(u32, i32, i32, String)>,
    sel: usize,
    top: usize,
    paths: Vec<std::path::PathBuf>,
}

const ROW: i32 = 14;
const LIST_Y: i32 = 60;

impl Picker {
    fn new(g: &GameDir) -> Picker {
        let files = source::list_files(g);
        let paths = files.iter().map(|(d, n)| source::listed_path(g, d, n)).collect();
        Picker { files, seed: 1, edit: Default::default(), panel: None, log: Vec::new(), sel: 0, top: 0, paths }
    }

    fn rows(&self) -> usize {
        self.files.len() + 1
    }

    fn visible(&self) -> usize {
        ((H - LIST_Y - 30) / ROW) as usize
    }

    fn source(&self, i: usize) -> Source {
        if i == 0 {
            Source::NewCity(self.seed, self.edit.clone())
        } else {
            Source::File(self.paths[i - 1].to_string_lossy().into_owned())
        }
    }

    #[cfg(windows)]
    fn event(&mut self, ev: platform::win32::Event, win: &dyn Screen) -> Option<Source> {
        use platform::win32::Event;
        if let Some(p) = &mut self.panel {
            match ev {
                Event::Key(k) => match k & 0xFFFF {
                    0x26 => p.move_sel(-1),
                    0x28 => p.move_sel(1),
                    0x25 => p.step(-1),
                    0x27 => p.step(1),
                    0xBB | 0x6B => {
                        p.seed = p.seed.wrapping_add(1);
                        p.dirty = true;
                    }
                    0xBD | 0x6D => {
                        p.seed = p.seed.saturating_sub(1).max(1);
                        p.dirty = true;
                    }
                    0x2E | 0x08 => p.use_draw(),
                    0x52 => p.reset(),
                    // H (run 82 q): the city size, original / huge
                    #[cfg(feature = "fan-edition")]
                    0x48 => p.toggle_size(),
                    0x0D => return Some(p.source()),
                    0x1B => {
                        (self.seed, self.edit) = (p.seed, p.edit.clone());
                        self.panel = None;
                    }
                    _ => {}
                },
                Event::Click(x, y, false) => {
                    let (fx, fy) = win.to_frame(x, y);
                    p.click(fx, fy);
                }
                _ => {}
            }
            if let Some(p) = &self.panel {
                (self.seed, self.edit) = (p.seed, p.edit.clone());
            }
            return None;
        }
        match ev {
            Event::Key(k) => match k & 0xFFFF {
                0x26 => self.sel = self.sel.saturating_sub(1),
                0x28 => self.sel = (self.sel + 1).min(self.rows() - 1),
                0x21 => self.sel = self.sel.saturating_sub(self.visible()),
                0x22 => self.sel = (self.sel + self.visible()).min(self.rows() - 1),
                0x0D => return Some(self.source(self.sel)),
                0x4C if self.sel == 0 => self.panel = Some(layout_panel::LayoutPanel::new(self.seed, self.edit.clone())),
                0xBB | 0x6B => self.seed = self.seed.wrapping_add(1),
                0xBD | 0x6D => self.seed = self.seed.saturating_sub(1).max(1),
                _ => {}
            },
            Event::Wheel(_, _, d) => {
                let n = (d.unsigned_abs() as usize / 120).max(1) * 3;
                self.sel = if d > 0 { self.sel.saturating_sub(n) } else { (self.sel + n).min(self.rows() - 1) };
            }
            Event::Click(x, y, false) => {
                let (_, fy) = win.to_frame(x, y);
                if fy >= LIST_Y {
                    let i = self.top + ((fy - LIST_Y) / ROW) as usize;
                    if i < self.rows() {
                        if i == self.sel {
                            return Some(self.source(i));
                        }
                        self.sel = i;
                    }
                }
            }
            _ => {}
        }
        let vis = self.visible();
        if self.sel < self.top {
            self.top = self.sel;
        } else if self.sel >= self.top + vis {
            self.top = self.sel + 1 - vis;
        }
        None
    }

    fn draw(&mut self, f: &mut Frame, art: &Art, error: Option<&str>) {
        f.fill(0, 0, W, H, 0x101418);
        self.log.clear();
        if let Some(p) = &self.panel {
            p.draw(f, art, &mut self.log);
            if let Some(e) = error {
                f.ctext(&art.font, 0xFF6060, 20, 44, e);
                self.log.push((0xFF6060, 20, 44, e.to_string()));
            }
            return;
        }
        f.ctext(&art.font, INK, 20, 30, "Open a city: click twice (or Up / Down and Enter). + / - change the new city's seed, L edits its layout. Esc quits.");
        if let Some(e) = error {
            f.ctext(&art.font, 0xFF6060, 20, 44, e);
        }
        for (row, i) in (self.top..self.rows()).take(self.visible()).enumerate() {
            let y = LIST_Y + row as i32 * ROW;
            if i == self.sel {
                f.fill(16, y - 1, W - 32, ROW, 0x304860);
            }
            let text = if i == 0 {
                format!("New city from the generator, seed {}{}", self.seed, if self.edit.is_empty() { "" } else { ", edited layout (L)" })
            } else { format!("{}  /  {}", self.files[i - 1].0, self.files[i - 1].1) };
            f.ctext(&art.font, if i == 0 { 0xFFE080 } else { INK }, 24, y, &text);
        }
    }
}

/// An open city in the window.
struct Editor {
    city: City,
    pic: Frame,
    border: i32,
    masks: TileMasks,
    cam: Camera,
    t: Toggles,
    /// The tile under the mouse and the pinned tile.
    hover: Option<(i32, i32)>,
    pinned: Option<(i32, i32)>,
    info: Vec<String>,
    info_for: Option<(i32, i32)>,
    drag: Option<(i32, i32)>,
    last_territory_draw: std::time::Instant,
    /// The game's street view (`game::street_ui::Street`) centred on a tile, when it is shown instead of the plan
    /// (key S); its art loads on first use.
    street: Option<street_ui::Street>,
    street_on: bool,
    game_dir: GameDir,
    /// What the keys do now (an edit under way).
    mode: Mode,
    /// The last edit's result for the panel (text, is an error).
    msg: Option<(String, bool)>,
    /// The key that opened a text entry: its `WM_CHAR` follows and is not typed.
    eat_char: Option<char>,
    /// Where the city was last saved (the panel's "how to play it" note).
    saved_to: Option<std::path::PathBuf>,
    /// The unsaved-changes question of Esc (back to the list) and of closing the window: the same request again
    /// leaves.
    guard: guard::Guard,
    /// The panel's text lines of the last drawn frame (colour, x, y, width, text), for `--keys ... --dump`.
    panel_log: Vec<(u32, i32, i32, i32, String)>,
}

/// An edit under way.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Mode {
    Normal,
    /// N: typing a street's new name (Tab switches between the tile's row and column street).
    Rename { axis: editor_core::Axis, tile: (i32, i32), text: String },
    /// W: the first building is chosen, a click picks the second.
    Swap { from: (i32, i32) },
    /// B: the lot is chosen, a click picks the one-tile building to copy (the template).
    Build { lot: (i32, i32) },
    /// Ctrl+S: typing the path to save to.
    SaveAs { text: String },
    /// Ctrl+E: typing the folder to export the scenario into.
    Export { text: String },
}

const MAP: (i32, i32, i32, i32) = (0, TOP, W - PANEL, H - TOP);

impl Editor {
    fn new(g: &GameDir, art: &Art, city: City, t: Toggles) -> Editor {
        let (pic, border) = view::plan_picture(art, &city, t);
        let masks = TileMasks::new(&city);
        let mut e = Editor {
            city,
            pic,
            border,
            masks,
            cam: Camera { sx: 0.0, sy: 0.0, zoom: 1.0 },
            t,
            hover: None,
            pinned: None,
            info: Vec::new(),
            info_for: None,
            drag: None,
            last_territory_draw: std::time::Instant::now(),
            street: None,
            street_on: false,
            game_dir: g.clone(),
            mode: Mode::Normal,
            msg: None,
            eat_char: None,
            saved_to: None,
            guard: guard::Guard::default(),
            panel_log: Vec::new(),
        };
        e.fit();
        e
    }

    fn plan_size(&self) -> (i32, i32) {
        (self.masks.tw / 5 * plan::BLOCK, self.masks.th / 5 * plan::BLOCK)
    }

    /// Zoom and scroll so the whole city shows.
    fn fit(&mut self) {
        let (pw, ph) = self.plan_size();
        let b = 2 * plan::BLOCK;
        let z = (MAP.2 as f32 / (pw + b) as f32).min(MAP.3 as f32 / (ph + b) as f32).clamp(view::ZOOMS[0], 1.0);
        self.cam.zoom = z;
        self.cam.sx = (pw as f32 - MAP.2 as f32 / z) / 2.0;
        self.cam.sy = (ph as f32 - MAP.3 as f32 / z) / 2.0;
    }

    fn redraw_plan(&mut self, art: &Art) {
        let (pic, border) = view::plan_picture(art, &self.city, self.t);
        self.pic = pic;
        self.border = border;
    }

    /// The window's close box / Alt+F4: `true` = quit now; with unsaved changes the first request only asks (the panel
    /// shows the question, as Esc to the list does) and a second one quits without saving.
    fn close_request(&mut self) -> bool {
        match self.guard.request(guard::Leave::Close, self.city.dirty()) {
            Ok(()) => true,
            Err(q) => {
                self.mode = Mode::Normal;
                self.msg = Some((q.into(), true));
                false
            }
        }
    }

    /// The window title: the file and the unsaved-changes mark.
    fn title(&self) -> String {
        format!("{TITLE} - {}{}", self.city.label, if self.city.dirty() { " * (unsaved changes)" } else { "" })
    }

    /// After an edit, undo or redo: the session was rebuilt from the model, so the plan picture, the tile masks, the
    /// info panel and the street view are made again (the street view stays on the same spot).
    fn refresh(&mut self, art: &Art) {
        self.redraw_plan(art);
        self.masks = TileMasks::new(&self.city);
        self.info_for = None;
        self.guard.reset();
        let centre = self.street.as_ref().map(|s| s.view.centre());
        self.street = None;
        if self.street_on {
            match street_ui::Street::new(&self.game_dir, &self.city.session, MAP.2, MAP.3) {
                Ok(mut s) => {
                    if let Some((x, y)) = centre {
                        s.view.centre_on(x, y, &self.city.session.world);
                    }
                    self.street = Some(s);
                }
                Err(e) => {
                    eprintln!("editor: street view: {e}");
                    self.street_on = false;
                }
            }
        }
    }

    fn report(&mut self, art: &Art, r: Result<String, String>) -> bool {
        match r {
            Ok(m) => {
                self.msg = Some((m, false));
                self.refresh(art);
                true
            }
            Err(e) => {
                self.msg = Some((e, true));
                false
            }
        }
    }

    fn undo(&mut self, art: &Art) {
        let r = self.city.undo(&self.game_dir).map(|u| if u { "undone".to_string() } else { "nothing to undo".to_string() });
        self.report(art, r);
    }

    fn redo(&mut self, art: &Art) {
        let r = self.city.redo(&self.game_dir).map(|u| if u { "redone".to_string() } else { "nothing to redo".to_string() });
        self.report(art, r);
    }

    /// The tiles of the building at `at` (the whole building for a multi-tile one, else just the tile).
    fn group(&self, at: (i32, i32)) -> Vec<(i32, i32)> {
        let g = self.city.core.as_ref().filter(|_| at.0 >= 0 && at.1 >= 0).and_then(|c| c.building_group((at.0 as u32, at.1 as u32)).ok());
        match g {
            Some(g) if !g.is_empty() => g.into_iter().map(|(x, y)| (x as i32, y as i32)).collect(),
            _ => vec![at],
        }
    }

    fn street_name(&self, axis: editor_core::Axis, tile: (i32, i32)) -> String {
        self.city.core.as_ref().and_then(|c| c.street_name(axis, edit::street_of(axis, tile.0, tile.1))).unwrap_or_default()
    }

    /// Enter in a text entry: rename the street or save. A refused rename or save keeps the entry open with the
    /// error in the panel.
    fn commit(&mut self, art: &Art) {
        match std::mem::replace(&mut self.mode, Mode::Normal) {
            Mode::Rename { axis, tile, text } => {
                let e = edit::Edit::Rename { axis, index: edit::street_of(axis, tile.0, tile.1), name: text.clone() };
                let r = e.run(&mut self.city, &self.game_dir);
                if !self.report(art, r) {
                    self.mode = Mode::Rename { axis, tile, text };
                }
            }
            Mode::Export { text } => {
                let e = self.city.default_entry();
                match self.city.export_scenario(&self.game_dir, std::path::Path::new(text.trim()), &e) {
                    Ok(x) => self.msg = Some((format!("exported {}; see {} for how to add it to the game", x.dat.display(), x.readme.display()), false)),
                    Err(err) => {
                        self.msg = Some((err, true));
                        self.mode = Mode::Export { text };
                    }
                }
            }
            Mode::SaveAs { text } => match self.city.save_as(&self.game_dir, std::path::Path::new(text.trim())) {
                Ok(p) => {
                    self.msg = Some((format!("saved {}", p.display()), false));
                    self.saved_to = Some(p);
                    self.guard.reset();
                }
                Err(e) => {
                    self.msg = Some((e, true));
                    self.mode = Mode::SaveAs { text };
                }
            },
            m => self.mode = m,
        }
    }

    /// The edit keys and the text entries; `true` when the event was used. Ctrl+Z / Ctrl+Y undo / redo, Ctrl+S save
    /// as, N rename a street, W swap two buildings' looks.
    #[cfg(windows)]
    fn edit_event(&mut self, art: &Art, ev: &platform::win32::Event, win: &dyn Screen) -> bool {
        use platform::win32::Event;
        use platform::{KEY_ALT, KEY_CTRL, KEY_SHIFT};
        // the longest text an entry takes (a longer name is still typed past the limit, so editor_core's refusal shows)
        let max = match self.mode {
            Mode::Rename { .. } => 2 * editor_core::MAX_STREET_NAME,
            Mode::SaveAs { .. } | Mode::Export { .. } => 260,
            _ => 0,
        };
        if max > 0 {
            match *ev {
                Event::Char(c) => {
                    let ch = char::from_u32(c).unwrap_or('\0');
                    if self.eat_char.take().is_some_and(|e| e.eq_ignore_ascii_case(&ch)) {
                        return true;
                    }
                    let (Mode::Rename { text, .. } | Mode::SaveAs { text } | Mode::Export { text }) = &mut self.mode else { unreachable!() };
                    if c == 8 {
                        text.pop();
                    } else if c >= 0x20 && c != 0x7F && text.chars().count() < max {
                        text.push(ch);
                    }
                    true
                }
                Event::Key(k) => {
                    match k & 0xFFFF {
                        0x1B => {
                            self.mode = Mode::Normal;
                            self.msg = Some(("cancelled".into(), false));
                        }
                        0x0D => self.commit(art),
                        0x09 => {
                            if let Mode::Rename { axis, tile, .. } = self.mode.clone() {
                                let axis = match axis {
                                    editor_core::Axis::Horizontal => editor_core::Axis::Vertical,
                                    editor_core::Axis::Vertical => editor_core::Axis::Horizontal,
                                };
                                self.mode = Mode::Rename { axis, tile, text: self.street_name(axis, tile) };
                            }
                        }
                        _ => {}
                    }
                    true
                }
                _ => false,
            }
        } else {
            match *ev {
                // (not Ctrl+Shift+M: the New HQ key below; this arm used to take it and drop it)
                Event::Key(k) if k & KEY_CTRL != 0 && k & KEY_ALT == 0 && k & (KEY_SHIFT | 0xFFFF) != KEY_SHIFT | 0x4D => match k & 0xFFFF {
                    0x5A => {
                        self.undo(art);
                        true
                    }
                    0x59 => {
                        self.redo(art);
                        true
                    }
                    0x45 => {
                        if self.city.core.is_none() {
                            self.msg = Some(("no file model: nothing to export".into(), true));
                        } else {
                            let text = City::default_scenario_dir().to_string_lossy().into_owned();
                            self.mode = Mode::Export { text };
                            self.eat_char = None;
                        }
                        true
                    }
                    0x53 => {
                        if self.city.core.is_none() {
                            self.msg = Some(("a generated city has no file model yet: nothing to save".into(), true));
                        } else {
                            let text = self.saved_to.clone().unwrap_or_else(|| self.city.default_save_path()).to_string_lossy().into_owned();
                            self.mode = Mode::SaveAs { text };
                            self.eat_char = None;
                        }
                        true
                    }
                    _ => false,
                },
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT) == 0 && k & 0xFFFF == 0x4E => {
                    match self.pinned.or(self.hover) {
                        _ if self.city.core.is_none() => self.msg = Some(("a generated city has no file model yet: open a file to edit".into(), true)),
                        Some(tile) => {
                            let axis = editor_core::Axis::Horizontal;
                            self.mode = Mode::Rename { axis, tile, text: self.street_name(axis, tile) };
                            self.eat_char = Some('n');
                            self.msg = None;
                        }
                        None => self.msg = Some(("point at a tile (or pin one) first".into(), true)),
                    }
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT) == 0 && k & 0xFFFF == 0x57 => {
                    match (&self.mode, self.pinned.or(self.hover)) {
                        (Mode::Swap { .. } | Mode::Build { .. }, _) => {
                            self.mode = Mode::Normal;
                            self.msg = Some(("cancelled".into(), false));
                        }
                        _ if self.city.core.is_none() => self.msg = Some(("a generated city has no file model yet: open a file to edit".into(), true)),
                        (_, Some(from)) => {
                            self.mode = Mode::Swap { from };
                            self.pinned = Some(from);
                            self.msg = None;
                        }
                        (_, None) => self.msg = Some(("point at a building (or pin one) first".into(), true)),
                    }
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT) == 0 && k & 0xFFFF == 0x4C && matches!(self.mode, Mode::Normal) => {
                    // L: clear the picked one-tile business to a lot
                    match self.pinned.or(self.hover) {
                        _ if self.city.core.is_none() => self.msg = Some(("a generated city has no file model yet: open a file to edit".into(), true)),
                        Some(at) => {
                            let r = edit::Edit::Lot { at: (at.0 as u32, at.1 as u32) }.run(&mut self.city, &self.game_dir);
                            self.report(art, r);
                        }
                        None => self.msg = Some(("point at a one-tile business (or pin one) first".into(), true)),
                    }
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT) == 0 && k & 0xFFFF == 0x58 && matches!(self.mode, Mode::Normal) => {
                    // X: remove the picked building (its tiles become lots); Shift+X: every building of its block
                    let r = match (self.pinned.or(self.hover), self.city.core.is_some()) {
                        (_, false) => Err("a generated city has no file model yet: open a file to edit".to_string()),
                        (None, _) => Err("point at a building (or pin one) first".to_string()),
                        (Some(at), true) => {
                            let at = (at.0 as u32, at.1 as u32);
                            let e = if k & KEY_SHIFT != 0 { edit::Edit::ClearBlock { at } } else { edit::Edit::Remove { at } };
                            e.run(&mut self.city, &self.game_dir)
                        }
                    };
                    self.report(art, r);
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT) == 0 && k & KEY_SHIFT != 0 && k & 0xFFFF == 0x4B && matches!(self.mode, Mode::Normal) => {
                    // Shift+K: sell the gang's lots of the picked block (then K makes it a park)
                    let r = match (self.pinned.or(self.hover), self.city.core.is_some()) {
                        (_, false) => Err("a generated city has no file model yet: open a file to edit".to_string()),
                        (None, _) => Err("point at a block (or pin a tile) first".to_string()),
                        (Some(at), true) => edit::Edit::SellLots { at: (at.0 as u32, at.1 as u32) }.run(&mut self.city, &self.game_dir),
                    };
                    self.report(art, r);
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT) == 0 && k & KEY_SHIFT != 0 && k & 0xFFFF == 0x55 && matches!(self.mode, Mode::Normal) => {
                    // Shift+U: the blocks from the pinned tile to the pointed one become one lot group with the tiles of
                    // the nearest lot group of that shape that the edit takes, in this city or in the city as opened
                    // (run 68 b)
                    let r = match (self.pinned, self.hover, self.city.core.as_ref()) {
                        (_, _, None) => Err("a generated city has no file model yet: open a file to edit".to_string()),
                        (None, _, _) | (_, None, _) => Err("pin a tile of one corner block, then point at the opposite corner block".to_string()),
                        (Some(a), Some(b), Some(core)) => {
                            let (a, b) = ((a.0 as u32, a.1 as u32), (b.0 as u32, b.1 as u32));
                            // a lot group of this city, else of the city as opened (a split lot group's own tiles)
                            let from = match blocks::merge_template(core, None, a, b) {
                                Some(t) => Some((t, edit::LotFrom::This)),
                                None => self.city.opened().and_then(|o| blocks::merge_template(core, Some(o), a, b)).map(|t| (t, edit::LotFrom::Opened)),
                            };
                            match from {
                                Some((t, from)) => edit::Edit::MergeLot { a, b, template: t, from }.run(&mut self.city, &self.game_dir),
                                // why: the blocks' own refusal (checked with the first lot group), else no template
                                None => Err(blocks::merge_template_refusal(core, a, b)),
                            }
                        }
                    };
                    self.report(art, r);
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT | KEY_SHIFT) == 0 && k & 0xFFFF == 0x55 && matches!(self.mode, Mode::Normal) => {
                    // U: the lot group of the picked tile becomes park blocks with the tiles of the nearest park block
                    // that the edit takes (run 67 j)
                    let r = match (self.pinned.or(self.hover), self.city.core.as_ref()) {
                        (_, None) => Err("a generated city has no file model yet: open a file to edit".to_string()),
                        (None, _) => Err("point at a lot block (or pin a tile) first".to_string()),
                        (Some(at), Some(core)) => {
                            let at = (at.0 as u32, at.1 as u32);
                            match blocks::split_template(&self.game_dir, core, at) {
                                Some(t) => blocks::split_lot(&mut self.city, &self.game_dir, at, t),
                                // why: the group's own refusal (checked with any park block), else no usable park
                                None => Err(match core.park_templates().first() {
                                    Some(t) => blocks::split_refusal(&self.game_dir, core, at, (t.0 * 5 + 2, t.1 * 5 + 2)),
                                    None => None,
                                }
                                .unwrap_or_else(|| "the city has no park block with a plain street ring to copy".to_string())),
                            }
                        }
                    };
                    self.report(art, r);
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT | KEY_SHIFT) == 0 && k & 0xFFFF == 0x4B && matches!(self.mode, Mode::Normal) => {
                    // K: the block of the picked tile becomes a park with the layout of the nearest park block
                    let r = match (self.pinned.or(self.hover), self.city.core.as_ref()) {
                        (_, None) => Err("a generated city has no file model yet: open a file to edit".to_string()),
                        (None, _) => Err("point at a block (or pin a tile) first".to_string()),
                        (Some(at), Some(core)) => {
                            let at = (at.0 as u32, at.1 as u32);
                            let me = (at.0 / 5, at.1 / 5);
                            let d = |b: &(u32, u32)| b.0.abs_diff(me.0) + b.1.abs_diff(me.1);
                            match core.park_templates().into_iter().filter(|b| *b != me).min_by_key(d) {
                                Some(t) => blocks::make_park(&mut self.city, &self.game_dir, at, (t.0 * 5 + 2, t.1 * 5 + 2)),
                                None => Err("the city has no park block to copy a layout from".to_string()),
                            }
                        }
                    };
                    self.report(art, r);
                    true
                }
                Event::Key(k) if (k & (KEY_CTRL | KEY_ALT) == 0 || k & (KEY_CTRL | KEY_ALT | KEY_SHIFT) == KEY_CTRL | KEY_SHIFT && k & 0xFFFF == 0x4D) && matches!(k & 0xFFFF, 0x4D | 0x4F | 0x46) && matches!(self.mode, Mode::Normal) => {
                    // M: move the HQ of the gang that owns the picked HQ building there; O: open / close the picked
                    // gang business; F: put it up for sale / take it off; Shift+M: the picked building becomes a new HQ
                    // of the gang that owns it (else of gang 0, the player's) and its HQ moves there; Ctrl+Shift+M: the
                    // same, run by a new HQ lieutenant as the start HQs (run 67 h)
                    let key = if k & 0xFFFF == 0x4D && k & KEY_SHIFT != 0 { 0x14D } else { k & 0xFFFF };
                    let lieutenant = k & KEY_CTRL != 0;
                    match (self.pinned.or(self.hover), self.city.core.as_ref()) {
                        (_, None) => self.msg = Some(("a generated city has no file model yet: open a file to edit".into(), true)),
                        (None, _) => self.msg = Some(("point at a building (or pin one) first".into(), true)),
                        (Some(at), Some(core)) => {
                            let at = (at.0 as u32, at.1 as u32);
                            let e = match key {
                                0x4D => (0..core.gang_count()).find(|&g| core.hq_targets(g).contains(&at)).map(|gang| edit::Edit::MoveHq { gang, to: at }).ok_or_else(|| {
                                    let t: Vec<_> = (0..core.gang_count()).map(|g| core.hq_targets(g)).collect();
                                    format!("no gang can move its HQ to {},{} (targets per gang: {t:?})", at.0, at.1)
                                }),
                                0x14D => Ok(edit::Edit::NewHq { gang: hq::owner_gang(core, at).unwrap_or(0), at, lieutenant }),
                                0x4F => core.building_state(at).map(|s| edit::Edit::Open { at, open: !s.open }).ok_or_else(|| "not a business building".to_string()),
                                _ => core.building_state(at).map(|s| edit::Edit::Sale { at, sale: !s.for_sale }).ok_or_else(|| "not a business building".to_string()),
                            };
                            let r = e.and_then(|e| e.run(&mut self.city, &self.game_dir));
                            self.report(art, r);
                        }
                    }
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT) == 0 && k & 0xFFFF == 0x50 && matches!(self.mode, Mode::Normal) => {
                    // P: the picked building's owner to the next gang (0 -> 1 -> 2 -> 3 -> nobody); Shift+P: its
                    // controller (the gang runs it) the same way
                    match (self.pinned.or(self.hover), self.city.core.as_ref()) {
                        (_, None) => self.msg = Some(("a generated city has no file model yet: open a file to edit".into(), true)),
                        (None, _) => self.msg = Some(("point at a building (or pin one) first".into(), true)),
                        (Some(at), Some(core)) => {
                            let at = (at.0 as u32, at.1 as u32);
                            let r = match core.owner_site(at) {
                                Ok(_) => {
                                    let run = k & KEY_SHIFT != 0;
                                    let to = owner::next_owner(core, at, run);
                                    edit::Edit::Owner { at, to, run }.run(&mut self.city, &self.game_dir)
                                }
                                Err(e) => Err(e.to_string()),
                            };
                            self.report(art, r);
                        }
                    }
                    true
                }
                Event::Key(k) if k & (KEY_CTRL | KEY_ALT) == 0 && k & 0xFFFF == 0x42 && matches!(self.mode, Mode::Normal) => {
                    // B: build on the picked lot, then a click on a one-tile building picks the template
                    match self.pinned.or(self.hover) {
                        _ if self.city.core.is_none() => self.msg = Some(("a generated city has no file model yet: open a file to edit".into(), true)),
                        Some(lot) => {
                            self.mode = Mode::Build { lot };
                            self.pinned = Some(lot);
                            self.msg = None;
                        }
                        None => self.msg = Some(("point at a lot (or pin one) first".into(), true)),
                    }
                    true
                }
                Event::Key(k) if k & 0xFFFF == 0x1B && matches!(self.mode, Mode::Swap { .. } | Mode::Build { .. }) => {
                    self.mode = Mode::Normal;
                    self.msg = Some(("cancelled".into(), false));
                    true
                }
                Event::Click(x, y, false) if matches!(self.mode, Mode::Build { .. }) => {
                    let (fx, fy) = win.to_frame(x, y);
                    let Mode::Build { lot } = self.mode else { unreachable!() };
                    if let Some(to) = self.tile_at(fx, fy) {
                        self.mode = Mode::Normal;
                        self.pinned = Some(lot);
                        let e = edit::Edit::Build { lot: (lot.0 as u32, lot.1 as u32), template: (to.0 as u32, to.1 as u32) };
                        let r = e.run(&mut self.city, &self.game_dir);
                        self.report(art, r);
                    }
                    true
                }
                Event::Click(x, y, false) if matches!(self.mode, Mode::Swap { .. }) => {
                    let (fx, fy) = win.to_frame(x, y);
                    let Mode::Swap { from } = self.mode else { unreachable!() };
                    if let Some(to) = self.tile_at(fx, fy) {
                        self.mode = Mode::Normal;
                        self.pinned = Some(to);
                        let (a, b) = ((from.0 as u32, from.1 as u32), (to.0 as u32, to.1 as u32));
                        // a multi-tile building swaps with another whole building
                        let e = if self.group(from).len() > 1 { edit::Edit::SwapMulti { a, b } } else { edit::Edit::Swap { a, b } };
                        let r = e.run(&mut self.city, &self.game_dir);
                        self.report(art, r);
                    }
                    true
                }
                _ => false,
            }
        }
    }

    /// Switches between the plan and the street view. The street view opens centred on the pinned (else the
    /// hovered, else the plan's centre) tile; going back centres the plan on the street view's centre.
    fn toggle_street(&mut self) {
        if self.street_on {
            self.street_on = false;
            if let Some(s) = &self.street {
                let (x, y) = s.view.centre();
                let (px, py) = (x as f32 * plan::BLOCK as f32 / 480.0, y as f32 * plan::BLOCK as f32 / 480.0);
                self.cam.sx = px - MAP.2 as f32 / 2.0 / self.cam.zoom;
                self.cam.sy = py - MAP.3 as f32 / 2.0 / self.cam.zoom;
            }
            return;
        }
        if self.street.is_none() {
            match street_ui::Street::new(&self.game_dir, &self.city.session, MAP.2, MAP.3) {
                Ok(s) => self.street = Some(s),
                Err(e) => {
                    eprintln!("editor: street view: {e}");
                    return;
                }
            }
        }
        let (tx, ty) = self.pinned.or(self.hover).unwrap_or_else(|| {
            let (px, py) = self.cam.to_plan(MAP.2 / 2, MAP.3 / 2);
            ((px * 5.0 / plan::BLOCK as f32) as i32, (py * 5.0 / plan::BLOCK as f32) as i32)
        });
        if let Some(s) = &mut self.street {
            s.view.centre_on(tx * 96 + 48, ty * 96 + 48, &self.city.session.world);
        }
        self.street_on = true;
    }

    /// The frame pixel at the centre of map tile (tx, ty) as the plan shows it now (`--keys` `tile:` / `pin:`), when
    /// it is on the map area and picks that tile back.
    fn tile_centre(&self, tx: i32, ty: i32) -> Option<(i32, i32)> {
        if self.street_on {
            return None;
        }
        let tile = plan::BLOCK as f32 / 5.0;
        let x = MAP.0 + (((tx as f32 + 0.5) * tile - self.cam.sx) * self.cam.zoom).floor() as i32;
        let y = MAP.1 + (((ty as f32 + 0.5) * tile - self.cam.sy) * self.cam.zoom).floor() as i32;
        (self.tile_at(x, y) == Some((tx, ty))).then_some((x, y))
    }

    /// The state for `--keys ... --dump` (`App::dump`).
    fn dump(&self, art: &Art) -> String {
        let t = |p: Option<(i32, i32)>| p.map_or("-".to_string(), |(x, y)| format!("{x},{y}"));
        let mut s = String::new();
        s += &format!("mode: {:?}
", self.mode);
        s += &format!("pinned: {}
hover: {}
", t(self.pinned), t(self.hover));
        match &self.msg {
            Some((m, true)) => s += &format!("msg: error: {m}
"),
            Some((m, false)) => s += &format!("msg: ok: {m}
"),
            None => s += "msg: -
",
        }
        s += &format!("dirty: {}
undo: {}
redo: {}
", self.city.dirty(), self.city.hist.can_undo(), self.city.hist.can_redo());
        s += &format!("asked: {:?}
", self.guard.asked());
        s += &format!("saved_to: {}
", self.saved_to.as_ref().map_or("-".to_string(), |p| p.display().to_string()));
        s += &format!("street: {}
zoom: {:.2}
cam: {:.1},{:.1}
", self.street_on, self.cam.zoom, self.cam.sx, self.cam.sy);
        s += &format!("toggles: grid {} roads {} river {} territory {} hq {}
", self.t.grid, self.t.roads, self.t.river, self.t.territory, self.t.hq);
        for (c, x, y, w, text) in &self.panel_log {
            s += &format!("panel: {c:06X} {x} {y} {w} | {text}
");
        }
        s
    }

    fn tile_at(&self, fx: i32, fy: i32) -> Option<(i32, i32)> {
        let (x, y) = (fx - MAP.0, fy - MAP.1);
        if x < 0 || y < 0 || x >= MAP.2 || y >= MAP.3 {
            return None;
        }
        if self.street_on {
            return match self.street.as_ref()?.pick(x, y)? {
                plan::Selection::Place { tx, ty, .. } => Some((tx, ty)),
                plan::Selection::Object(_) => None,
            };
        }
        let (px, py) = self.cam.to_plan(x, y);
        let tile = plan::BLOCK as f32 / 5.0;
        let (tx, ty) = ((px / tile).floor() as i32, (py / tile).floor() as i32);
        (tx >= 0 && ty >= 0 && tx < self.masks.tw && ty < self.masks.th).then_some((tx, ty))
    }

    #[cfg(windows)]
    fn event(&mut self, art: &Art, ev: platform::win32::Event, win: &dyn Screen) -> Option<Action> {
        use platform::win32::Event;
        let was_normal = self.mode == Mode::Normal;
        if self.edit_event(art, &ev, win) {
            // a text entry or a pick opened: an earlier unsaved-changes question no longer stands (else Esc, Ctrl+S,
            // Esc to cancel the entry, Esc left without asking while the panel said "cancelled")
            if was_normal && self.mode != Mode::Normal {
                self.guard.reset();
            }
            return None;
        }
        let step = 64.0 / self.cam.zoom;
        if self.street_on {
            if let Some(s) = &mut self.street {
                let world = &self.city.session.world;
                match ev {
                    Event::Key(k) if (0x25..=0x28).contains(&(k & 0xFFFF)) => {
                        let (dx, dy) = [(-96, 0), (0, -48), (96, 0), (0, 48)][(k & 0xFFFF) as usize - 0x25];
                        s.view.sx += dx;
                        s.view.sy += dy;
                        s.view.clamp(world);
                        return None;
                    }
                    Event::Mouse(x, y, buttons) if buttons & 2 != 0 => {
                        let (fx, fy) = win.to_frame(x, y);
                        if let Some((lx, ly)) = self.drag {
                            s.view.sx = (s.view.sx - (fx - lx)) & !3;
                            s.view.sy -= fy - ly;
                            s.view.clamp(world);
                        }
                        self.drag = Some((fx, fy));
                        return None;
                    }
                    _ => {}
                }
            }
        }
        match ev {
            Event::Key(k) => match k & 0xFFFF {
                0x1B if self.street_on => self.toggle_street(),
                0x1B => match self.guard.request(guard::Leave::ToList, self.city.dirty()) {
                    Ok(()) => return Some(Action::Back),
                    Err(q) => self.msg = Some((q.into(), true)),
                },
                0x53 => self.toggle_street(),
                0x25 => self.cam.sx -= step,
                0x27 => self.cam.sx += step,
                0x26 => self.cam.sy -= step,
                0x28 => self.cam.sy += step,
                0xBB | 0x6B | 0x21 => self.cam.zoom_by(1, MAP.2 / 2, MAP.3 / 2),
                0xBD | 0x6D | 0x22 => self.cam.zoom_by(-1, MAP.2 / 2, MAP.3 / 2),
                0x24 => self.fit(),
                0x47 => self.t.grid = !self.t.grid,
                0x52 => self.t.roads = !self.t.roads,
                0x56 => self.t.river = !self.t.river,
                0x54 => {
                    self.t.territory = !self.t.territory;
                    self.redraw_plan(art);
                }
                0x20 => self.pinned = None,
                0x48 => self.t.hq = !self.t.hq,
                _ => {}
            },
            Event::Mouse(x, y, buttons) => {
                let (fx, fy) = win.to_frame(x, y);
                if buttons & 2 != 0 {
                    if let Some((lx, ly)) = self.drag {
                        self.cam.sx -= (fx - lx) as f32 / self.cam.zoom;
                        self.cam.sy -= (fy - ly) as f32 / self.cam.zoom;
                    }
                    self.drag = Some((fx, fy));
                } else {
                    self.drag = None;
                }
                self.hover = self.tile_at(fx, fy);
            }
            Event::Move(x, y) => {
                let (fx, fy) = win.to_frame(x, y);
                self.hover = self.tile_at(fx, fy);
            }
            Event::Wheel(x, y, d) if !self.street_on && d != 0 => {
                let (fx, fy) = win.to_frame(x, y);
                let (mx, my) = (fx - MAP.0, fy - MAP.1);
                if mx >= 0 && my >= 0 && mx < MAP.2 && my < MAP.3 {
                    self.cam.zoom_by(d.signum(), mx, my);
                }
            }
            Event::Click(x, y, false) => {
                let (fx, fy) = win.to_frame(x, y);
                let t = self.tile_at(fx, fy);
                self.pinned = if t.is_some() && t == self.pinned { None } else { t.or(self.pinned) };
            }
            _ => {}
        }
        let (pw, ph) = self.plan_size();
        self.cam.clamp(MAP.2, MAP.3, pw, ph);
        None
    }

    fn draw(&mut self, f: &mut Frame, art: &Art) {
        // the Territory overlay cycles the gangs every 500 ms (overlays::phase): redraw the plan picture then
        if self.t.territory && self.last_territory_draw.elapsed().as_millis() >= 250 {
            self.redraw_plan(art);
            self.last_territory_draw = std::time::Instant::now();
        }
        match (&mut self.street, self.street_on) {
            (Some(s), true) => s.render(f, art, &self.city.session, MAP.0, MAP.1),
            _ => {
                view::draw_map(f, MAP, &self.pic, self.border, &self.cam, self.t, &self.masks);
                if self.t.hq {
                    view::draw_hqs(f, MAP, &self.cam, &view::hqs(&self.city));
                }
                if let Some((tx, ty)) = self.pinned {
                    view::draw_hover(f, MAP, &self.cam, tx, ty);
                }
                // while picking, the whole building (every tile of a multi-tile one) is marked
                if let Mode::Swap { from } = self.mode {
                    for (tx, ty) in self.group(from) {
                        view::draw_hover(f, MAP, &self.cam, tx, ty);
                    }
                }
                if let (Mode::Swap { .. } | Mode::Build { .. }, Some(h)) = (&self.mode, self.hover) {
                    for (tx, ty) in self.group(h) {
                        view::draw_hover(f, MAP, &self.cam, tx, ty);
                    }
                }
                if let Some((tx, ty)) = self.hover {
                    view::draw_hover(f, MAP, &self.cam, tx, ty);
                }
            }
        }
        // the panel (each text line also goes to `panel_log`, for `--keys ... --dump`)
        let (px, py) = (W - PANEL, TOP);
        f.fill(px, py, PANEL, H - TOP, 0x181C22);
        f.fill(px, py, 1, H - TOP, 0x506070);
        let shown = self.pinned.or(self.hover);
        if shown != self.info_for {
            self.info = shown.map(|(tx, ty)| inspect::lines(&mut self.city, tx, ty)).unwrap_or_default();
            self.info_for = shown;
        }
        let mut p = Panel { f, art, log: Vec::new() };
        // the key help at the bottom, laid out first: the text above stops before it
        let mut help: Vec<(u32, String)> = vec![(DIM, "Overlays:".into())];
        for (k, name, on) in [("G", "grid of blocks", self.t.grid), ("R", "road layer", self.t.roads), ("V", "river", self.t.river), ("T", "gang turf", self.t.territory), ("H", "gang HQs", self.t.hq)] {
            help.push((if on { 0x80FF80 } else { DIM }, format!("{k}  {name}  {}", if on { "on" } else { "off" })));
        }
        let nav = if self.street_on {
            "Arrows / right-drag pan, S / Esc back to the plan"
        } else {
            "Arrows / right-drag pan, Home fit, + / - or the mouse wheel zoom, a click pins a tile (Space frees it), S street view, Esc back to the list"
        };
        let keys = "Edit: N rename street (Tab: the column), W swap looks, L business to lot, B build on a lot, K park, Shift+K sell lots, U split lot group, Shift+U merge blocks (pin a corner), \
                    X remove building, Shift+X clear block, M move HQ, Shift+M new HQ (Ctrl+Shift+M: with a new lieutenant), O open / close, \
                    F for sale, P / Shift+P owner / controller, Ctrl+Z / Ctrl+Y undo / redo, Ctrl+S save as, Ctrl+E export scenario";
        for text in [nav, keys] {
            for part in gfx::flow_lines(art, text, PANEL - 16) {
                help.push((DIM, part));
            }
        }
        let help_top = H - 6 - help.len() as i32 * 13 - 8;
        let mut y = py + 8;
        p.text(0xFFE080, px + 8, y, &self.city.label);
        y += 14;
        let c = &self.city.world().game.city;
        p.text(DIM, px + 8, y, &format!("{} x {} blocks, zoom {:.2}x", c.blocks_w, c.blocks_h, self.cam.zoom));
        y += 14;
        let model = match &self.city.core {
            Some(_) if self.city.issues.is_empty() => "file model: loaded, valid".to_string(),
            Some(_) => format!("file model: {} issue(s): {}", self.city.issues.len(), self.city.issues[0]),
            None => "generated city (no file yet)".to_string(),
        };
        p.wrap(&mut y, DIM, &model);
        // the edit under way, the last result, how to play a saved city
        y += 4;
        match &self.mode {
            Mode::Normal => {}
            Mode::Rename { axis, tile, text } => {
                let i = edit::street_of(*axis, tile.0, tile.1);
                p.wrap(&mut y, 0xFFE080, &format!("Rename the {} {i} ({}):", edit::axis_name(*axis), self.street_name(*axis, *tile)));
                p.entry(&mut y, &format!("{}_", text.to_uppercase()));
                p.wrap(&mut y, DIM, "Enter renames, Tab the other street, Esc cancels");
            }
            Mode::Swap { from } => {
                let what = if self.group(*from).len() > 1 { "multi-tile building" } else { "building" };
                p.wrap(&mut y, 0xFFE080, &format!("Swap the look of the {what} at {},{} with: click the other one (W / Esc cancels)", from.0, from.1));
            }
            Mode::Build { lot } => {
                p.wrap(&mut y, 0xFFE080, &format!("Build on the lot at {},{}: click a one-tile building to copy (B / Esc cancels)", lot.0, lot.1));
            }
            Mode::Export { text } => {
                let e = self.city.default_entry();
                p.wrap(&mut y, 0xFFE080, &format!("Export as scenario \"{}\" ({}) into the folder (never the game folder):", e.title, e.file));
                p.entry(&mut y, &format!("{text}_"));
                p.wrap(&mut y, DIM, "Enter exports (+ Scenario.txt and README.txt), Esc cancels");
            }
            Mode::SaveAs { text } => {
                p.wrap(&mut y, 0xFFE080, "Save as (never into the game folder):");
                p.entry(&mut y, &format!("{text}_"));
                p.wrap(&mut y, DIM, "Enter saves, Esc cancels");
            }
        }
        if let Some((m, err)) = &self.msg {
            p.wrap(&mut y, if *err { 0xFF6060 } else { 0x80FF80 }, m);
        }
        if let (Some(sp), false) = (&self.saved_to, self.city.dirty()) {
            p.wrap(&mut y, DIM, &edit::play_note(sp));
        } else if self.city.dirty() {
            p.wrap(&mut y, 0xFFB060, "unsaved changes (Ctrl+S saves)");
        }
        y += 8;
        if self.info.is_empty() {
            p.text(DIM, px + 8, y, "Point at the map.");
        }
        // the tile's lines, as many as fit above the key help (the pinned note keeps its line)
        let bottom = help_top - if self.pinned.is_some() { 17 } else { 0 };
        let wrap_w = PANEL - 16;
        'info: for line in &self.info {
            let indent = if line.starts_with("  ") { 10 } else { 0 };
            for (n, part) in gfx::flow_lines(art, line.trim_start(), wrap_w - indent).into_iter().enumerate() {
                if y + 13 > bottom - 13 {
                    p.text(DIM, px + 8, y, "...");
                    y += 13;
                    break 'info;
                }
                p.text(if indent > 0 || n > 0 { INK } else { 0xA0D0FF }, px + 8 + indent, y, &part);
                y += 13;
            }
        }
        if self.pinned.is_some() {
            y += 4;
            p.text(DIM, px + 8, y, "(pinned: click or Space to free)");
        }
        let mut y = help_top;
        for (n, (colour, text)) in help.iter().enumerate() {
            p.text(*colour, px + 8, y, text);
            // a gap after the overlay list
            y += if n == 5 { 17 } else if n == 0 { 14 } else { 13 };
        }
        self.panel_log = p.log;
    }
}

/// The info panel's text drawing (`Editor::draw`): draws each line and keeps it for `--keys ... --dump`.
struct Panel<'a> {
    f: &'a mut Frame,
    art: &'a Art,
    log: Vec<(u32, i32, i32, i32, String)>,
}

impl Panel<'_> {
    fn text(&mut self, colour: u32, x: i32, y: i32, text: &str) {
        self.f.ctext(&self.art.font, colour, x, y, text);
        self.log.push((colour, x, y, Frame::ctext_width(&self.art.font, text), text.to_string()));
    }

    /// `text` flowed into the panel's width, a line each 13 pixels from `y` down.
    /// `text` flowed into the panel's width; a word wider than the panel (a long path in the Save As entry) is
    /// broken between characters.
    fn lines(&self, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        for part in gfx::flow_lines(self.art, text, PANEL - 16) {
            let mut line = String::new();
            for ch in part.chars() {
                line.push(ch);
                if Frame::ctext_width(&self.art.font, &line) > PANEL - 16 && line.chars().count() > 1 {
                    line.pop();
                    out.push(std::mem::replace(&mut line, ch.to_string()));
                }
            }
            out.push(line);
        }
        out
    }

    /// `text` flowed into the panel's width, a line each 13 pixels from `y` down.
    fn wrap(&mut self, y: &mut i32, colour: u32, text: &str) {
        for line in self.lines(text) {
            self.text(colour, W - PANEL + 8, *y, &line);
            *y += 13;
        }
    }

    /// A text entry's field: its background behind every line of the text.
    fn entry(&mut self, y: &mut i32, text: &str) {
        let n = self.lines(text).len() as i32;
        self.f.fill(W - PANEL + 6, *y - 1, PANEL - 12, n * 13 + 1, 0x303C4C);
        self.wrap(y, INK, text);
    }
}
