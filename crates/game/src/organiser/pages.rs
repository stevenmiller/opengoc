// SPDX-License-Identifier: GPL-3.0-or-later
//! The full-spread organiser pages of the right-hand nav tabs (docs/systems/frontend.md, ui.md "Drawing the
//! organiser"): **Newspaper** (pages (0xB, 0xB), draw 0x477910, records `+0x1408` = 0x7AE840), **Graphs** ((0xC,
//! 0xC), draw 0x477E70, records `+0x140C` = 0x7AEA98, data `Graph_prepare` 0x440390), **City Maps** ((2, 2),
//! draws 0x472B90 / 0x472AD0, records `+0x13D4` = 0x7AC7A0) and **Game Options** ((0xD, 0xD), draw 0x4780F0,
//! records `+0x1410` = 0x7AF078). Positions are the 800×600 records (relative to the organiser origin).

use super::confirm;
use super::*;
use crate::gfx::Sp;
use crate::org_rec;
use crate::plan;
use std::path::PathBuf;

/// Sprite files of these pages (load order of 0x5FDF90).
const NEWS: u8 = 18;
const NEWS1: u8 = 19;
const GRAPH: u8 = 20;
const GRAPH1: u8 = 21;
const SAVE: u8 = 22;
const SAVE1: u8 = 23;
const MAP: u8 = 4;

/// Newspaper sections in button order (zones 0x65..0x6A, tooltips 434–439) and the `Org_news_add` 0x59DE70 kind
/// that fills each: kind 5 → Business Moves, 2 → Law Enforcement, 1 → Crimes, 4 → Charitable Acts, 6 → Deaths,
/// 3 → Political News (lists `+0x3BD0..+0x3BE4`, counts `+0x3B78..+0x3B8C`).
pub(super) static SECTIONS: std::sync::LazyLock<[&str; 6]> = std::sync::LazyLock::new(|| [formats::tables::ui_text::exe(0x7A2554), formats::tables::ui_text::exe(0x7A2564), "Crimes", formats::tables::ui_text::exe(0x7A257C), "Deaths", formats::tables::ui_text::exe(0x7A2594)]);

/// Graph categories (zones 0x68..0x6E, `Graph_draw` 0x43E730 axis label / title).
static GRAPH_CATS: std::sync::LazyLock<[(&str, &str); 7]> = std::sync::LazyLock::new(|| [
    (formats::tables::ui_text::exe(0x79AF2C), formats::tables::ui_text::exe(0x79AF38)),
    (formats::tables::ui_text::exe(0x79AF50), "Assets"),
    (formats::tables::ui_text::exe(0x79AF64), formats::tables::ui_text::exe(0x79AF78)),
    (formats::tables::ui_text::exe(0x79AF90), formats::tables::ui_text::exe(0x79AF90)),
    (formats::tables::ui_text::exe(0x79AFA8), formats::tables::ui_text::exe(0x79AFB4)),
    ("Crimes", "Crimes"),
    (formats::tables::ui_text::exe(0x79AFD4), formats::tables::ui_text::exe(0x79AFD4)),
]);

/// The newspaper's SP-font text records (member `+0x1408`: 800 set 0x7AE840, 640 set 0x4CF0 lower), `i16 x, y,
/// u16 w, h`; all have fg = bg = 0xFF (own colours). Made by 0x5FD8A0 (0x629E10 with the SP fonts), filled by
/// 0x629F40 (centred) / 0x629EC0 (left) and drawn by 0x6298E0 (at 640 3 pixels higher).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NewsRec {
    pub off: u32,
    pub r800: (i32, i32, i32, i32),
    pub r640: (i32, i32, i32, i32),
}

/// `+0x4E` the paper's name (title font, centred).
pub(super) const NR_NAME: NewsRec = NewsRec { off: 0x4E, r800: (105, 60, 586, 40), r640: (87, 45, 470, 40) };
/// `+0xE6` / `+0xFA` headline / sub-headline without a portrait.
pub(super) const NR_HEAD: NewsRec = NewsRec { off: 0xE6, r800: (50, 199, 664, 54), r640: (41, 158, 534, 54) };
pub(super) const NR_SUB: NewsRec = NewsRec { off: 0xFA, r800: (50, 249, 664, 30), r640: (41, 201, 534, 30) };
/// `+0x10E` / `+0x122` headline / sub-headline beside the portrait.
pub(super) const NR_HEAD_P: NewsRec = NewsRec { off: 0x10E, r800: (135, 199, 579, 50), r640: (106, 158, 468, 50) };
pub(super) const NR_SUB_P: NewsRec = NewsRec { off: 0x122, r800: (135, 249, 579, 30), r640: (106, 201, 468, 30) };
/// `+0x190` the section title (title font, centred).
pub(super) const NR_SECTION: NewsRec = NewsRec { off: 0x190, r800: (90, 60, 613, 50), r640: (41, 45, 523, 50) };
/// `+0x21E` the article (leader font, left).
pub(super) const NR_ARTICLE: NewsRec = NewsRec { off: 0x21E, r800: (132, 216, 501, 300), r640: (106, 177, 402, 300) };

impl NewsRec {
    /// (x, y, w) in frame pixels of the current set (640: the twin, y − 3 as 0x6298E0 draws it).
    fn px(&self, f: &Frame, ox: i32, oy: i32) -> (i32, i32, i32) {
        if f.small {
            let (x, y, w, _) = self.r640;
            (x, y - 3, w)
        } else {
            let (x, y, w, _) = self.r800;
            (ox + x, oy + y, w)
        }
    }
}

// The centring offset `+0x2C` of the newspaper's sub-headline text object `+0x3BB8`, which lives as long as the
// organiser object (made by 0x5FD8A0 when `+0x3BB0` is 0; the organiser itself lives one visit, run 49 f6, so the
// offset is the new object's after each visit; here kept per thread across visits: the window loop draws the
// organiser on one thread, the tests on their own).
thread_local! {
    static SUB_DX: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

/// The sub-headline as 0x596640 sets it: centred in width `sw` when it is one line there (the offset kept in
/// [`SUB_DX`]), else left in `full_w` (+0xFA) with the kept offset. Returns the text and whether it was wrapped.
pub(super) fn sub_headline(art: &Art, sh: &str, sw: i32, full_w: i32) -> (SpText, bool) {
    let one = SpText::new(art, Sp::Leader, sh, full_w.max(sw), true);
    if one.lines.len() > 1 {
        // The wrapped sub-headline is LEFT-ALIGNED and NOT justified: measured on the original's frame, its words
        // are separated by less than 12 pixels and both lines start at the same x (the portrait record +0x122's
        // 135), while a justified flow spreads them to the box width (16-pixel gaps - the port's 218 word
        // components). Its `+0x2C` is 0: the centred attempt at the wide box leaves (664 - drawn width) / 2, but the
        // drawn text sits at the box's left edge (both lines start at 136).
        let mut st = SpText::new(art, Sp::Leader, sh, full_w, false);
        for l in &mut st.lines {
            l.1 = 0;
        }
        st.dx = 0;
        SUB_DX.set(0);
        (st, true)
    } else {
        SUB_DX.set(one.dx);
        (one, false)
    }
}

/// The newspaper's article panel +0x140 (file 19 #7: a 509 x 384 printed article block, not a thin rule; measured on
/// the original's frame, where it is drawn at (128, 310)) at y = a record y (800 / 640 set) + the height of a text
/// laid out above it. The text heights are real pixels of the frame, so at 640 the rule is placed in 640 pixels
/// (record x 104, y of the 640 set) and only then mapped to the virtual frame (run 33 G: it took the 800 record y
/// plus a 640 height, a few pixels off).
fn news_rule(f: &mut Frame, oa: &org_art::OrgArt, (ox, oy): (i32, i32), (y800, y640): (i32, i32), h: i32) -> (i32, i32, i32, i32) {
    if f.small {
        oa.draw(f, NEWS1, 7, org_rec::virt_640(104), org_rec::virt_640(y640 + h))
    } else {
        oa.draw(f, NEWS1, 7, ox + 128, oy + y800 + h)
    }
}

/// A laid-out SP text object (`TextObj` 0x6AEC00 after 0x6AEEB0 / 0x6AECD0): its lines with their justification
/// extras (`Text_flow` 0x6A3380, own-colours path 0x6A2F60), the centring offset `+0x2C` and the line height.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SpText {
    pub lines: Vec<(String, i32)>,
    pub dx: i32,
    pub line_h: i32,
}

// The printed title has three pixels of space at each letter's right edge.
// Use at most two of them to fit a long title above the section buttons.
fn title_spacing(width: i32, measure: impl Fn(i32) -> i32) -> i32 {
    [0, -1, -2].into_iter().find(|&spacing| measure(spacing) <= width).unwrap_or(-2)
}

fn draw_news_title(f: &mut Frame, art: &Art, rgb: &[u32; 256], text: &str, (x, y, width): (i32, i32, i32)) {
    if !art.print_ui {
        SpText::new(art, Sp::Title, text, width, true).draw(f, art, Sp::Title, rgb, (x, y));
        return;
    }
    let (font, _) = art.sp(Sp::Title);
    let measure = |spacing| Frame::ctext_width_sp(font, spacing, text);
    let spacing = title_spacing(width, measure);
    let small = f.small;
    f.small = false;
    f.sp_text(Sp::Title, font, spacing, rgb, x + (width - measure(spacing)) / 2, y, text, 0);
    f.small = small;
}

#[test]
fn printed_titles_use_only_the_spacing_they_need() {
    for record in [NR_NAME, NR_SECTION] {
        for width in [record.r640.2, record.r800.2] {
            for (excess, expected) in [(-10, 0), (0, 0), (1, -1), (20, -1), (21, -2), (40, -2)] {
                let measure = |spacing| width + excess + 20 * spacing;
                let spacing = title_spacing(width, measure);
                assert_eq!(spacing, expected);
                assert!(measure(spacing) <= width);
            }
        }
    }
}

impl SpText {
    /// Lays `text` out in `font` for a record `w` pixels wide. Centred (0x6AEEB0): `+0x2C` = (w − width) / 2 when
    /// the whole text (0x6A31E0) fits on one line, else 0; left (0x6AECD0) keeps `+0x2C` (0 for a new object).
    /// Lines step by the font's line height `+0x28` (largest glyph y + h).
    pub fn new(art: &Art, font: crate::gfx::Sp, text: &str, w: i32, centred: bool) -> SpText {
        let (g, draw_sp) = art.sp(font);
        // The *layout* (the line breaks, 0x6A3380's flow) walks the pen with the +1 glyph spacing, the *draw* uses the
        // font's own spacing (0 on the newspaper's SP fonts, 0x6A3310 via 0x5FEDF0): measured, with 0 in the layout
        // the shipped save's sub-headline stays on one line where the original wraps it into two. The centring
        // offset `+0x2C` follows the *drawn* width (measured: the original's masthead and headline are 20 and 23
        // pixels narrower than a +1 layout and are centred on that narrower width).
        let width = Frame::ctext_width_sp(g, draw_sp, text);
        let dx = if centred && width <= w { (w - width) >> 1 } else { 0 };
        let lines = if text.is_empty() { Vec::new() } else { crate::gfx::flow_sp(g, crate::gfx::CTEXT_SPACING, text, w) };
        SpText { lines, dx, line_h: crate::msgbox::line_height(g) }
    }

    /// The wrapped sub-headline beside a portrait is flowed again during drawing. At this point the font's
    /// spacing is its own (0), not the constructor's +1, and the clip is the portrait record's width. Preserve
    /// Text_flow's per-line justification: 0x6A3380 -> 0x6A2F60, measured on the original's live text object.
    fn portrait_subheadline(art: &Art, text: &str, width: i32) -> SpText {
        let (font, spacing) = art.sp(Sp::Leader);
        SpText {
            lines: crate::gfx::flow_sp(font, spacing, text, width),
            dx: 0,
            line_h: crate::msgbox::line_height(font),
        }
    }

    /// The layout height `+8` (0x6A36C0: lines × line height).
    pub fn height(&self) -> i32 {
        self.lines.len() as i32 * self.line_h
    }

    /// Draws the object at frame pixel `(x, y)` (0x6AF1D0: x + `+0x2C`); glyphs in the book palette `rgb`.
    pub fn draw(&self, f: &mut Frame, art: &Art, font: crate::gfx::Sp, rgb: &[u32; 256], (x, y): (i32, i32)) {
        let (g, sp) = art.sp(font);
        let small = f.small;
        f.small = false;
        for (i, (l, gap)) in self.lines.iter().enumerate() {
            f.sp_text(font, g, sp, rgb, x + self.dx, y + i as i32 * self.line_h, l, *gap);
        }
        f.small = small;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PgBtn {
    /// Newspaper: section 0..5, 6 = Front Page.
    Section(usize),
    Article(i32),
    /// Graphs: category 0..6, line / bar, your / all data.
    GraphCat(usize),
    GraphBar(bool),
    GraphAll(bool),
    /// City Maps: overlay item 0..9 of the group at (747, 175); the view group (746, 52) items 0..2.
    MapOverlay(usize),
    MapTool(usize),
    MapClick,
    ClosePage,
    /// Game Options.
    OptPanel(OptPanel),
    Slot(usize),
    Accept,
    Reject,
    QuitGame,
    /// The Quit panel's new-city (record `+0x68`, zone 0x6B) and restart (record `+0x5A`, zone
    /// 0x6C) buttons.
    NewCity,
    Restart,
    /// The Volume panel (soundopts.rs): knob 0 sound effects / 1 CD (zones 0x85 / 0x86), Mute SFX / Mute CD (0x7D /
    /// 0x7E), Test SFX's (0x8B).
    Knob(usize),
    Mute(u8),
    TestSfx,
    /// The CD player panel (soundopts.rs): Random / Continuous / Repeat Play (0x80..0x82), Ambient in City / in Gang
    /// Organizer (0x83 / 0x84), the track rows "Selection 1..4" = CD tracks 2..5 (0x87..0x8A).
    CdMode(usize),
    CdAmbient(u8),
    CdTrack(usize),
    /// GU48: a row of the Screen size list (screen_size.rs).
    Screen(i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OptPanel {
    None,
    Save,
    Load,
    Quit,
    Volume,
    Cd,
    /// The game-objectives button (record `+0x11E`, (105, 96) file 22 #64..66, zone 0x8C, tooltip 68; state
    /// `+0x428C`, open `+0x428D`): toggles the objectives window (handle `+0x4290`), a message box with the text
    /// of 0x704E30 (confirm.rs `objectives_text`) and OK. Disabled in a tutorial.
    Info,
    /// GU48: the Screen size list (screen_size.rs), not in the original.
    Screen,
}

/// The newspaper of the week (`sim::news::build`) and its pages per section button.
#[derive(Default)]
pub(super) struct News {
    pub paper: sim::news::Newspaper,
    /// Pages per section button (0x59E8A0: consecutive items joined with "\n\n" while they fit the article box).
    pub pages: [Vec<String>; 6],
    /// `None` = the front page (`+0x3BAE` = 1).
    pub section: Option<usize>,
    pub article: usize,
}

pub(super) struct Graph {
    /// `+0x4110`.
    pub cat: usize,
    /// `+0x3C7C` (bar) / `+0x3C7B` (line).
    pub bar: bool,
    /// `+0x3C7E` (all data) / `+0x3C7D` (your data).
    pub all: bool,
}

pub(super) struct Options {
    pub panel: OptPanel,
    pub slot: Option<usize>,
    /// The Save panel's name box `+0x41B8` (savename.rs) and the name `+0x4240` (None: freed, Accept off).
    pub edit: Option<super::savename::SaveEdit>,
    pub name: Option<String>,
    /// The Quit panel's button states `+0x424C` / `+0x424B` / `+0x424A` (restart, new city, quit): 1 from the press
    /// until `+0x14C0` is free again (0x5EC440 clears all three then).
    pub pressed: [bool; 3],
    /// The Volume and CD player panels' state (soundopts.rs).
    pub snd: super::soundopts::SndUi,
    /// The slot under the mouse (zone 0x6D + k of the last frame): its texts in draw mode 1 (0x5EC440's tail).
    pub hover: Option<usize>,
    /// GU48: the size just picked, for the window loop.
    pub screen: Option<(i32, i32)>,
}

pub(super) struct MapPage {
    pub view: Option<plan::View>,
    /// The organiser's overlay flags `+0x4570` (a bit set, handed to every map window it opens; ltmap.rs).
    pub overlay: plan::Overlays,
}

impl Default for Graph {
    fn default() -> Graph {
        // the original's Bar Graph flag `+0x3C7C` is 1 after `Organiser_open` (measured in its own emulated organiser,
        // `tools/render_compare.py --suite`: the first Graphs page shows bars)
        Graph { cat: 0, bar: true, all: true }
    }
}

impl Default for Options {
    fn default() -> Options {
        Options { panel: OptPanel::None, slot: None, edit: None, name: None, pressed: [false; 3], snd: Default::default(), hover: None, screen: None }
    }
}

impl Default for MapPage {
    fn default() -> MapPage {
        MapPage { view: None, overlay: plan::Overlays::NONE }
    }
}

/// 0x7045F0's choice for the Quit panel's "new city" button: `Some(front-end page)` (6 Tutorials / 1 Scenarios)
/// when the game has an objective text (game `+0x86D8`: the tutorials' chunk 25, a front-end scenario's
/// description), else `None` (a new city in place, `Organiser::new_city`).
pub(super) fn new_city_choice(s: &Session) -> Option<u8> {
    s.world.game.settings.objective.as_ref()?;
    Some(if s.world.tutorial { 6 } else { 1 })
}

/// A file of the launch block ("Scenarios\Scene1.dat", "Tutorials\Tutorial1.dat") in the install.
fn launch_path(g: &formats::GameDir, file: &str) -> String {
    let rel = file.replace('\\', "/");
    let p = g.path(&rel);
    if p.is_file() { p.to_string_lossy().into_owned() } else { rel }
}

/// `Game_load` 0x450F80 of the launch block's file with `Launch_apply_leaders` 0x669190 (record 0): the scenario
/// again, its objective text and next file the launch strings.
fn launch_scenario(g: &formats::GameDir, s: &Session) -> Result<Session, String> {
    let l = &s.launch;
    let file = l.file.as_deref().ok_or("no launch file")?;
    if g.is_independent() {
        let mut ns = Session::new_game_with(g, file, &l.leader)?;
        ns.inherit_city_rules(s);
        ns.world.crt = s.world.crt;
        return Ok(ns);
    }
    let mut ns = Session::load(g, &launch_path(g, file))?;
    ns.inherit_city_rules(s);
    if let Some(t) = &l.text {
        ns.world.game.settings.objective = Some(t.bytes().chain([0]).collect());
    }
    ns.world.game.settings.next_scenario = Some(file.bytes().chain([0]).collect());
    // the C runtime generator is not reseeded: the informer draws (0x444940) continue from the main thread's state
    // (the organiser runs there, crate::crt); the sim thread's goes on (0x72BA90 is not run: no new thread)
    let leaders = [Some(l.leader.details())];
    if crate::crt::in_main() {
        // the world holds the main thread's generator; the new world takes it on (crate::crt::leave)
        let mut crt = s.world.crt;
        sim::new_game::start_scenario(&mut ns.world, &leaders, &mut crt);
        ns.world.crt = crt;
    } else {
        crate::crt::with_main(|crt| sim::new_game::start_scenario(&mut ns.world, &leaders, crt));
        ns.world.crt = s.world.crt;
    }
    ns.launch = l.clone();
    ns.launch.g25a8 = ns.world.game.settings.g_25a8;
    ns.launch_leader = s.launch_leader.clone();
    Ok(ns)
}

/// `Game_load_saved` 0x657D90 of the launch block's file (the launch block rewritten, record 0 kept).
fn launch_saved(g: &formats::GameDir, s: &Session) -> Result<Session, String> {
    let file = s.launch.file.as_deref().ok_or("no launch file")?;
    let mut ns = Session::load(g, &launch_path(g, file))?;
    ns.launch = crate::session_launch::LaunchBlock::after_saved_load(&ns, s.launch.leader.clone());
    ns.launch_leader = s.launch_leader.clone();
    ns.world.crt = s.world.crt.clone();
    Ok(ns)
}

/// GU53 starts each generated city with a fresh pool of predefined people and remembers
/// its own seed. Restore the old pool even on failure so the current game can continue.
pub(super) fn generated_city(g: &formats::GameDir, s: &mut Session, seed: u32, reset: bool) -> Result<Session, String> {
    if !reset || g.is_independent() || s.world.shared {
        return s.new_city_in_place(g, seed);
    }
    let entered = std::mem::take(&mut s.world.names_used.tail);
    let result = s.new_city_in_place(g, seed);
    s.world.names_used.tail = entered;
    let mut next = result?;
    next.world.game.city.g_86d4 = seed;
    Ok(next)
}

/// `Game_load_dispatch` 0x7047D0 (the Quit panel's restart, state 7): `srand(game +0x86D4)` (the start seed of the
/// current game), then by the objective text game `+0x86D8` and the launch block (session_launch.rs):
/// - no objective text: `Net_lobby_setup` + `Game_new_city` from the launch's set-up and record 0 at that seed,
///   the street names: the city of the game's start built again ([`Session::new_city_in_place`]);
/// - launch `+0x30` set and game `+0x2EC2` clear (a front-end scenario, or a loaded save of a tutorial):
///   `Game_load`(launch `+0x2C`) + `Launch_apply_leaders`: the scenario from its start;
/// - `+0x30` set and `+0x2EC2` set (a tutorial): `Game_load_saved`(launch `+0x2C`) + `Launch_apply_leaders`,
///   `+0x2EC2` = 1. After a tutorial's launch `+0x2C` is the tutorial's next file (chunk 25 `+0x86DC`,
///   "Scenarios\Scene1.dat" / "Scenarios\Scene2.dat"), a scenario layout: the saved-game loader fails on it
///   (emulator, run 34 AD: `Business_read` 0x46DA64 reads past the end of chunk 1) and 0x7047D0 ignores the result
///   (BUGS.md GU7). Not reproduced: here the tutorial file (`Session::source`) is loaded again
///   with the launch's leader and the flag (the run 34 AB behaviour);
/// - `+0x30` clear, `+0x2C` set: `Game_load_saved`(`+0x2C`); neither: the new city as above.
///
/// The game generator after a load runs from the file's stored value (the loader's own `srand`, rng.md), so the
/// `srand(+0x86D4)` matters only for the new city; nothing reseeds the C runtime generator (`_holdrand`), which
/// goes on from the game's state (a restarted tutorial: the game generator from the tutorial file, the CRT
/// continued). Then the organiser headers and `News_build`.
pub(super) fn restart(g: &formats::GameDir, s: &mut Session) -> Result<Session, String> {
    let seed = s.world.game.city.g_86d4;
    if s.world.game.settings.objective.is_none() {
        return generated_city(g, s, seed, crate::fixes::global().has("GU53"));
    }
    let l = &s.launch;
    if l.text.is_some() && l.file.is_some() {
        if s.world.tutorial {
            let mut ns = Session::start_tutorial(g, &s.source.to_string_lossy(), &l.leader)?;
            ns.inherit_city_rules(s);
            ns.launch_leader = s.launch_leader.clone().or(ns.launch_leader);
            ns.world.crt = s.world.crt.clone();
            return Ok(ns);
        }
        return launch_scenario(g, s);
    }
    if l.file.is_some() {
        return launch_saved(g, s);
    }
    s.new_city_in_place(g, seed)
}

/// The fallback of `Organiser_load_game` 0x703BC0 when `Game_load_saved` of the slot failed (no objective test):
/// launch `+0x30` set: game `+0x2EC2` clear -> `Game_load`(launch `+0x2C`) + leaders, set -> `Game_load_saved` +
/// leaders + the flag again; else launch `+0x2C` -> `Game_load_saved`; else a new city (`Net_lobby_setup`,
/// `Game_new_city`, street names, 0x46BB10) with the generator as it stands. `Game_load_saved` 0x657D90 reseeds
/// (`srand`(chunk 2's first u32)) only after the chunks 0x18, 0x19, 0, 0xB and 1 (run 50 f5, decompile): a slot
/// that does not open, or fails before chunk 2, leaves the generator as here; only a save damaged after chunk 2
/// would reseed it first (not modelled: the port's loader takes or rejects the whole file). `cleared`: the failed loader reached `Game_clear` 0x653560 (the file opened),
/// which zeroes `+0x2EC2`, so a tutorial's fallback is the scenario loader on its next file.
pub(super) fn load_fallback(g: &formats::GameDir, s: &Session, cleared: bool) -> Result<Session, String> {
    let l = &s.launch;
    if l.text.is_some() && l.file.is_some() {
        if s.world.tutorial && !cleared {
            let mut ns = Session::start_tutorial(g, &s.source.to_string_lossy(), &l.leader)?;
            ns.inherit_city_rules(s);
            ns.launch_leader = s.launch_leader.clone().or(ns.launch_leader);
            ns.world.crt = s.world.crt.clone();
            return Ok(ns);
        }
        return launch_scenario(g, s);
    }
    if l.file.is_some() {
        return launch_saved(g, s);
    }
    s.new_city_in_place(g, s.world.rng.seed)
}

/// The independent street catalogue uses three suffixes. Keep the space before each
/// suffix for measurement and drawing, but never start a line with the suffix.
fn crime_lines(font: &[formats::spr::Sprite], text: &str, width: i32) -> Vec<(String, i32)> {
    crate::gfx::flow_sp_with_breaks(font, crate::gfx::CTEXT_SPACING, text, width, |rest| {
        let word = rest.split(|c| !c.is_ascii_alphabetic()).next().unwrap_or_default();
        !matches!(word, ['S', 't'] | ['R', 'd'] | ['A', 'v', 'e'])
    })
}

fn article_text(art: &Art, section: usize, text: &str, width: i32) -> SpText {
    if section == 2 && !text.is_empty() && org_art::game_dir().is_some_and(|g| g.is_independent()) {
        let (font, _) = art.sp(Sp::Leader);
        SpText { lines: crime_lines(font, text, width), dx: 0, line_h: crate::msgbox::line_height(font) }
    } else {
        SpText::new(art, Sp::Leader, text, width, false)
    }
}

/// The newspaper (`News_build` 0x596662 in `sim::news`) paged per section like 0x59E8A0: a page starts with one
/// item and takes the next ones (joined with "\n\n") while the text still fits the article box (record `+0x21E`:
/// 501×300 at 800, 402×300 at 640), measured in the article's font (`SP_LEADER_FONT`, 0x6A36C0). The paper is the one
/// the session's organiser opening built (`Session::open_organiser`, with the original's effects on the world); a
/// world that never opened the organiser (headless `--organiser` renders) gets a fresh one without them.
pub(super) fn build_news(s: &Session, art: &Art, small: bool) -> News {
    let w = &s.world;
    let paper = s.paper.clone().unwrap_or_else(|| {
        // the default headline's CRT rand() draw from a copy of the main thread's generator (not advanced here)
        let draw = crate::crt::main_of(w).next() as u32;
        sim::news::build_with(w, crate::names::all(), draw, crate::fixes::global().week_options().fix_ge1)
    });
    let (_, _, aw, ah) = if small { NR_ARTICLE.r640 } else { NR_ARTICLE.r800 };
    let pages = std::array::from_fn(|k| {
        let items = paper.button(k);
        let mut out = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let mut page = items[i].clone();
            i += 1;
            while i < items.len() {
                let cand = format!("{page}\n\n{}", items[i]);
                if article_text(art, k, &cand, aw).height() > ah {
                    break;
                }
                page = cand;
                i += 1;
            }
            out.push(page);
        }
        out
    });
    News { paper, pages, section: None, article: 0 }
}

/// Word-wraps `text` to lines no wider than `w` pixels: `Text_flow` 0x6A3380 of the organiser text objects
/// (0x6AF0B0), `gfx::flow`.
pub(super) fn wrap(art: &Art, text: &str, w: i32) -> Vec<String> {
    crate::gfx::flow_lines(art, text, w)
}

/// History rows of the report: `[week][gang]` (report `+0x20`, 0x60 per week, 0x18 per gang), count `+0x320`.
fn history(w: &World) -> Vec<Vec<[i32; 6]>> {
    let r = &w.game.report;
    let n = (r.v_320 as usize).min(8);
    let gangs = w.gang_bytes();
    (0..n)
        .map(|wk| {
            (0..gangs)
                .map(|g| {
                    std::array::from_fn(|k| {
                        let at = sim::weekly_report::history_stride(gangs) * wk + 0x18 * g + 4 * k;
                        r.block_20.get(at..at + 4).map_or(0, |b| i32::from_le_bytes(b.try_into().unwrap()))
                    })
                })
                .collect()
        })
        .collect()
}

/// `Graph_prepare` 0x440390: per category, per gang (0..3; Fan run 82 aa: every gang column of the history,
/// `World::gang_bytes`) the values of the weeks in the history.
/// Power: `min(net worth / 1000, 20000) + hoods + blocks / 3` per gang, ×100 / the sum (i64), then the shares are
/// nudged by ±1 (gangs 0..3 in order) until they add up to 100. Loyalty = `+0x0C × 100 >> 8`.
pub(super) fn graph_data(w: &World) -> [Vec<Vec<i64>>; 7] {
    let h = history(w);
    let gangs = w.gang_bytes();
    let mut d: [Vec<Vec<i64>>; 7] = std::array::from_fn(|_| vec![Vec::new(); gangs]);
    for wk in &h {
        let p: Vec<i64> = wk.iter().map(|r| i64::from(if r[0] < 20_000_000 { r[0] / 1000 } else { 20_000 }) + i64::from(r[2]) + i64::from(r[1] / 3)).collect();
        let total: i64 = p.iter().sum();
        let mut sh: Vec<i64> = p.iter().map(|&x| if total != 0 { x * 100 / total } else { 0 }).collect();
        loop {
            let diff = 100 - sh.iter().sum::<i64>();
            if diff == 0 || total == 0 {
                break;
            }
            let step = diff.signum();
            for v in sh.iter_mut().take(diff.unsigned_abs().min(gangs as u64) as usize) {
                *v += step;
            }
        }
        for g in 0..gangs {
            d[0][g].push(sh[g]);
            d[1][g].push(i64::from(wk[g][0]));
            d[2][g].push(i64::from(wk[g][1]));
            d[3][g].push(i64::from(wk[g][2]));
            d[4][g].push(i64::from(wk[g][3]) * 100 >> 8);
            d[5][g].push(i64::from(wk[g][4]));
            d[6][g].push(i64::from(wk[g][5]));
        }
    }
    d
}

/// `t` shortened (letters dropped from the end) to at most `max` pixels wide.
fn fit_text(art: &Art, t: &str, max: i32) -> String {
    let mut out: String = t.to_string();
    while !out.is_empty() && Frame::text_width(art, &out) > max {
        out.pop();
    }
    out
}

/// What `Graph_draw` 0x43E730 reads: the graph copy (confirm.rs [`confirm::GRAPH_MEM`]: count `+0x3CAC`, then
/// per category 4 gangs x 8 weeks and the local player's 8), the category `+0x4110`, Bar Graph `+0x3C7C`, All Gangs
/// `+0x3C7E`, the week game `+0x2594`, and the book palette indices of the four gangs (0x7AF9FC[`Gang_display_slot`]
/// of game `+0x1FC + 4 k`) and of the local player (0x7AF9FC[game `+0x214 + +0x505`]).
pub(super) struct GraphIn<'a> {
    pub mem: &'a [i32],
    pub cat: usize,
    pub bar: bool,
    pub all: bool,
    pub week: i32,
    /// One ink per gang column of the copy (four in a game of up to four gangs).
    pub gang_ink: Vec<u32>,
    pub me_ink: u32,
}

/// The value steps of 0x440180 / 0x43FE60 (the last one a sentinel).
const GRAPH_STEPS: [i32; 25] = [
    1, 2, 5, 10, 20, 25, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 25000, 50000, 100000, 200000, 500000, 1000000, 2000000,
    5000000, 10000000, 0x7FF0_BDBF,
];

/// The y step of 0x440180 (one series) / 0x43FE60 (four): the first step of [`GRAPH_STEPS`] from `min_step` on that
/// is at least ceil((max - min(min, 0)) / `rows`) (a range of 0 counts as 1); the values become `(v << 7) / step`.
fn graph_scale(vals: &[i32], rows: i32, min_step: i32) -> (i32, Vec<i64>) {
    let mut lo = 0x7FF0_BDBF_i32;
    let mut hi = 0x800F_4240_u32 as i32;
    for &v in vals {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let lo = lo.min(0);
    let mut range = hi.wrapping_sub(lo);
    if range == 0 {
        range = 1;
    }
    let per = range / rows + i32::from(range % rows != 0);
    let mut i = 0;
    if min_step > 1 {
        i += 1;
        while GRAPH_STEPS[i] < min_step {
            i += 1;
        }
    }
    while i + 1 < GRAPH_STEPS.len() && GRAPH_STEPS[i] < per {
        i += 1;
    }
    let step = GRAPH_STEPS[i];
    (step, vals.iter().map(|&v| (i64::from(v) << 7) / i64::from(step)).collect())
}

/// The line of 0x441110 in colour `c`, end point excluded: a vertical line is one pixel wide and drawn only
/// downwards; other lines are `t` pixels thick upwards from each point; a steep line also sets its end point.
fn graph_line(g: &mut Frame, c: u32, (x0, y0): (i32, i32), (x1, y1): (i32, i32), t: i32) {
    let mut put = |x: i32, y: i32, n: i32| {
        for k in 0..n {
            g.fill(x, y - k, 1, 1, c);
        }
    };
    let (dx, dy) = (x1 - x0, y1 - y0);
    if dx == 0 {
        for y in y0..y1 {
            put(x0, y, 1);
        }
    } else if dy == 0 {
        for x in x0..x1 {
            put(x, y0, t);
        }
    } else {
        let ((x0, y0), y1, dx, dy) = if dx < 0 { ((x1, y1), y0, -dx, -dy) } else { ((x0, y0), y1, dx, dy) };
        let (ady, sy) = (dy.abs(), dy.signum());
        let (mut x, mut y, mut err) = (x0, y0, 0);
        if dx < ady {
            while y != y1 {
                put(x, y, t);
                y += sy;
                err += dx;
                if err >= ady {
                    err -= ady;
                    x += 1;
                }
            }
            put(x, y, t);
        } else {
            for _ in 0..dx {
                put(x, y, t);
                x += 1;
                err += ady;
                if err >= dx {
                    err -= dx;
                    y += sy;
                }
            }
        }
    }
}

/// `Graph_draw` 0x43E730: the graph surface (`w` x `h`, pixels = book palette indices, 0 = the colour key) in the
/// tooltip font (`Graphics\TooltipFont.spr`, loaded by `Graph_prepare` 0x440390 into `+0x4114`, height `+0x4118`).
/// Left margin L = width("9999") + font height + 4, plot width pw = w - L - 1, height ph = h - 3 fh - 5, 21 y rows
/// of ph / 21, 8 columns of pw / 8. Texts and axes in index 1 (`Text_flow`(text, 0, 1), 0x441110 colour 1):
/// - "Week" at (L + 1 + (pw - 4) / 2, h - fh - 1) (centred by its letter count, not its width);
/// - x labels 1..8 (week < 9) or week - 7 .. week at y ph + 3, centred in the column (bar) or on its left edge;
/// - y labels k step for k = 0..20 at x L - width - 2, y (ph - k ystep) - fh / 2 + 1: "%i" below a step of 1000
///   (Power / Loyalty only up to 100), "%iK" (step / 1000 k) below 100000, else "%i.%iM"; a 2-px tick at
///   (L - 2, ph + 1 - k ystep) for each drawn label;
/// - the category label turned 90 degrees (read upwards) at x 0, y (ph - its width) / 2 (0x5D0D10);
/// - ticks between the columns (bar: 7 at L + k col, 3 px) or on their edges (line: 8 at L + k col, 2 px); the axes
///   y = ph + 1 (x L..w) and x = L (y 0..ph);
/// - bars per week, All Gangs: four bars of (pw / 32 - 1) px from x L + 1 + i col, gangs 0..3; else one bar four
///   times that wide in the player's colour; height (scaled ystep) >> 7 down to row ph (none when <= 0);
/// - lines from week i - 1 to week i between the columns' left edges, 3 px thick, y = ph + 1 - (scaled ystep >> 7);
///   All Gangs draws gangs 0..3 for each week in turn (the three extra surfaces `+0x3C9C..+0x3CA4` it fills with the
///   other gang orders are never shown: `+0x3CA8`, the surface 0x477E70 blits, is always set to `+0x3C98`).
/// The scale: 0x43FE60 over all four gangs or 0x440180 over the player's copy ([`graph_scale`], 21 rows, the
/// smallest step 5 for Suspicion). With no weeks recorded only the axes and the labels (step 1, or 5) remain.
pub(super) fn graph_draw(g: &GraphIn, font: &[formats::spr::Sprite], w: i32, h: i32, independent: bool) -> Frame {
    let mut s = Frame::new(w, h);
    let fh = crate::msgbox::line_height(font);
    let tw = |t: &str| Frame::ctext_width(font, t);
    let l = tw("9999") + fh + 4;
    let pw = w - l - 1;
    let ph = h - 3 * fh - 5;
    let ystep = ph / 21;
    let col = pw >> 3;
    let bw = (pw >> 5) - 1;
    // Fan, more than four gangs (run 82 aa): All Gangs' bars share the column (pw / 8 / gangs - 1 px each); the
    // player's single bar keeps the original's four-bar width
    let gang_bw = if confirm::graph_gangs(g.mem) > 4 { (col / confirm::graph_gangs(g.mem) as i32) - 1 } else { bw };
    let n = usize::try_from(g.mem.first().copied().unwrap_or(0)).unwrap_or(0).min(8);
    let gangs = confirm::graph_gangs(g.mem);
    let base = 1 + confirm::graph_stride(gangs) * g.cat.min(6);
    let row = |k: usize, i: usize| g.mem.get(base + 8 * k + i).copied().unwrap_or(0);
    let min_step = if g.cat == 6 { 5 } else { 0 };
    let (step, scaled): (i32, Vec<Vec<i64>>) = if g.all {
        let vals: Vec<i32> = (0..gangs).flat_map(|k| (0..n).map(move |i| (k, i))).map(|(k, i)| row(k, i)).collect();
        let (st, v) = graph_scale(&vals, 21, min_step);
        (st, (0..gangs).map(|k| v[k * n..(k + 1) * n].to_vec()).collect())
    } else {
        let vals: Vec<i32> = (0..n).map(|i| row(gangs, i)).collect();
        let (st, v) = graph_scale(&vals, 21, min_step);
        (st, vec![v])
    };
    let height = |v: i64| ((v * i64::from(ystep)) >> 7) as i32;
    s.ctext(font, 1, l + 1 + ((pw - 4) >> 1), h - fh - 1, "Week");
    for i in 0..8 {
        let t = if g.week < 9 { (i + 1).to_string() } else { (g.week + i - 7).to_string() };
        let wd = tw(&t);
        let dx = if g.bar { (col - wd) >> 1 } else { -1 - (wd >> 1) };
        s.ctext(font, 1, l + 1 + i * col + dx, ph + 3, &t);
    }
    let cap = if matches!(g.cat, 0 | 4) { 100 } else { 99_999_999 };
    let mut drawn = 0;
    for k in 0..21 {
        let v = k * step;
        let t = if step < 1000 {
            if v > cap {
                continue;
            }
            v.to_string()
        } else if step < 100_000 {
            format!("{}K", step / 1000 * k)
        } else {
            format!("{}.{}M", v / 1_000_000, (v % 1_000_000) / 100_000)
        };
        drawn += 1;
        s.ctext(font, 1, l - tw(&t) - 2, ph - k * ystep - fh / 2 + 1, &t);
    }
    let label = GRAPH_CATS[g.cat.min(6)].0;
    let lw = tw(label);
    if lw > 0 {
        let mut src = Frame::new(lw, fh);
        src.ctext(font, 1, 0, 0, label);
        let y0 = (ph - lw) >> 1;
        for j in 0..lw {
            for i in 0..fh {
                let p = src.px[(i * lw + (lw - 1 - j)) as usize];
                if p != 0 {
                    s.fill(i, y0 + j, 1, 1, p);
                }
            }
        }
    }
    for k in 0..drawn {
        graph_line(&mut s, 1, (l - 2, ph + 1 - k * ystep), (l, ph + 1 - k * ystep), 1);
    }
    let (ticks, tick_h) = if g.bar { (1..8, 3) } else { (0..8, 2) };
    for k in ticks {
        graph_line(&mut s, 1, (l + k * col, ph + 1), (l + k * col, ph + 1 + tick_h), 1);
    }
    graph_line(&mut s, 1, (l, ph + 1), (w, ph + 1), 1);
    graph_line(&mut s, 1, (l, 0), (l, ph + 1), 1);
    let inks: Vec<u32> = if g.all { g.gang_ink.to_vec() } else { vec![g.me_ink] };
    if g.bar {
        let width = if g.all { gang_bw } else { 4 * bw };
        for i in 0..n {
            for (k, ser) in scaled.iter().enumerate() {
                let hh = height(ser[i]);
                if hh > 0 {
                    s.fill(l + 1 + i as i32 * col + k as i32 * gang_bw, ph + 1 - hh, width, hh, inks.get(k).copied().unwrap_or(0));
                }
            }
        }
    } else {
        let y = |v: i64| ph + 1 - height(v);
        for i in 1..n {
            let x0 = l + 1 + (i as i32 - 1) * col;
            for (k, ser) in scaled.iter().enumerate() {
                graph_line(&mut s, inks.get(k).copied().unwrap_or(0), (x0, y(ser[i - 1])), (x0 + col, y(ser[i])), 3);
            }
        }
        if independent && g.all && n >= 2 {
            // Mark each shared sample in legend order. Compare raw values, since distinct
            // values can land on the same pixel. Empty gang slots have no ink.
            for i in 0..n {
                let mut ties = std::collections::BTreeMap::new();
                for (k, &ink) in inks.iter().take(gangs).enumerate() {
                    if ink != 0 {
                        let (_, colors) = ties.entry(row(k, i)).or_insert_with(|| (y(scaled[k][i]), Vec::new()));
                        colors.push(ink);
                    }
                }
                for (cy, colors) in ties.into_values().filter(|(_, colors)| colors.len() > 1) {
                    if cy > ph + 1 {
                        continue;
                    }
                    let width = colors.len() as i32 * 4;
                    let x = l + 1 + (i as i32 * col - width / 2).max(0);
                    let top = (cy - 4).min(ph - 7);
                    s.fill(x, top, width + 2, 9, 1);
                    for (j, &ink) in colors.iter().enumerate() {
                        s.fill(x + 1 + j as i32 * 4, top + 1, 4, 7, ink);
                    }
                }
            }
        }
    }
    s
}

/// The slot list records of the Game Options page (`+0x1410` = 0x7AF078 and its 640 twin): the panel sprite
/// `+0x136`, the 12 name text records `+0x1BC + 0x14 k` and the 12 date records `+0x2AC + 0x14 k`.
struct SlotRecs {
    list: org_rec::Pair<org_rec::SprRec>,
    names: [org_rec::Pair<org_rec::TextRec>; 12],
    dates: [org_rec::Pair<org_rec::TextRec>; 12],
}

static SLOT_RECS: std::sync::OnceLock<Option<SlotRecs>> = std::sync::OnceLock::new();

/// Tests: the slot records are there (the game folder's exe).
#[cfg(test)]
pub(super) struct SlotRecsProbe;

#[cfg(test)]
impl SlotRecsProbe {
    pub(super) fn get() -> Option<()> {
        SlotRecs::get().map(|_| ())
    }
}

impl SlotRecs {
    const OPTIONS: u32 = 0x7AF078;

    fn load(exe: &[u8]) -> Option<SlotRecs> {
        let txt = |off: u32| org_rec::read(exe, Self::OPTIONS, off, org_rec::TextRec::parse);
        let mut names = Vec::new();
        let mut dates = Vec::new();
        for k in 0..12u32 {
            names.push(txt(0x1BC + 0x14 * k)?);
            dates.push(txt(0x2AC + 0x14 * k)?);
        }
        Some(SlotRecs {
            list: org_rec::read(exe, Self::OPTIONS, 0x136, org_rec::SprRec::parse)?,
            names: names.try_into().ok()?,
            dates: dates.try_into().ok()?,
        })
    }

    fn get() -> Option<&'static SlotRecs> {
        SLOT_RECS.get_or_init(|| org_art::exe().and_then(|e| SlotRecs::load(&e))).as_ref()
    }
}

/// The save slots' records read (organiser.rs `warm_up`).
pub(super) fn warm_slot_recs() {
    let _ = SlotRecs::get();
}

// Only shorten the list label. The selection card and file operations use the
// original stem. Glyphs stay at native size even on the compact spread.
fn slot_prefix(name: &str, width: i32, measure: impl Fn(&str) -> i32) -> &str {
    for (i, ch) in name.char_indices() {
        if measure(&name[..i + ch.len_utf8()]) > width {
            return &name[..i];
        }
    }
    name
}

fn slot_label(name: &str, width: i32, measure: impl Fn(&str) -> i32) -> String {
    if measure(name) <= width {
        return name.to_owned();
    }
    let room = width - measure("...");
    if room < 0 {
        return String::new();
    }
    let prefix = slot_prefix(name, room, measure);
    format!("{}...", prefix.trim_end())
}

// The Save editor only holds twelve characters. Keep the existing filename
// separate from the editable value, and handle even a single unbroken word.
fn slot_caption(f: &mut Frame, art: &Art, card: (i32, i32, i32, i32), mut name: &str) {
    let (x, y, w, h) = card;
    let (left, mut top) = f.map(x, y + h);
    let width = f.map(x + w, 0).0 - left;
    let line = crate::msgbox::line_height(&art.font) + 4;
    let small = f.small;
    f.small = false;
    while !name.is_empty() {
        let part = slot_prefix(name, width - 16, |s| Frame::text_width(art, s));
        if part.is_empty() { break; }
        f.fill(left, top, width, line, 0xE5D7AE);
        f.text(art, left + 8, top + 2, part);
        top += line;
        name = &name[part.len()..];
    }
    f.small = small;
}

// Glyph widths are physical pixels even on the compact spread. Keep the
// clock inside the name field, before the divider and the original date.
fn slot_columns(left: i32, date: i32, clock_width: i32) -> (i32, i32) {
    let clock = date - 14 - clock_width;
    (clock - left - 4, clock)
}

/// The zone of a text record (0x62A800: x .. x + w and y .. y + h inclusive, at the organiser origin), in the
/// frame's button coordinates (virtual on the 640 frame).
pub(super) fn slot_zone(small: bool, t: org_rec::Pair<org_rec::TextRec>, ox: i32, oy: i32) -> (i32, i32, i32, i32) {
    if small {
        let r = t.r640;
        let v = org_rec::virt_640;
        (v(r.x), v(r.y), v(r.x + r.w + 1) - v(r.x), v(r.y + r.h + 1) - v(r.y))
    } else {
        let r = t.r800;
        (ox + r.x, oy + r.y, r.w + 1, r.h + 1)
    }
}

/// The map window of the 640 set in frame pixels: an edge of the 800 two-page map record `+0x13D4` (0x7AC7A0:
/// left 56, top 51, right 745, bottom 574) goes to the 640 record's edge (0x7A7AB0: 44, 40, 597, 459), others are
/// scaled by 4/5 (`org_art::map_edge_640`).
pub(super) fn small_view(v: &plan::View) -> plan::View {
    let recs = org_art::get().and_then(|a| a.map_rec);
    // The book origin (`+0x45FC/+0x4600`) is 0 in the 640 set's virtual 800x600 layout.
    let m = |axis: usize, a: i32| org_art::map_edge_640(recs, axis, a);
    let (x, y) = (m(0, v.x), m(1, v.y));
    plan::View { x, y, w: m(0, v.x + v.w) - x, h: m(1, v.y + v.h) - y, ..*v }
}

/// The player's headquarters (gang `+0x2D0`) in plan pixels.
fn hq(s: &Session) -> Option<(i32, i32)> {
    let p = &sim::week::gang_data(&s.world, s.player()).pos_2d0;
    (p.x >= 0).then(|| (plan::plan_px(p.x, 48), plan::plan_px(p.y, 48)))
}

/// Writes the live world as a save (like `--save-out`, save_out.rs: chunk order and flags of the loaded file;
/// `World::game_save` runs `Week_fix_references` on the live world first, as `Game_save` 0x65D320).
fn save_to(s: &mut Session, out: &std::path::Path, previous: Option<PathBuf>) -> Result<(), String> {
    // the bytes first, then a temp file and a rename: a failed save never destroys the slot's old file
    let file = crate::save_out::file_bytes(s)?;
    write_slot_bytes(out, previous, &file)?;
    s.save_book(out, &file);
    Ok(())
}

/// `Organiser_autosave` 0x7041E0 (organiser state 6 after the streets button, ui.md): deletes the slot's previous
/// autosave (the name of the slot list `+0x41A4` / `+0x41A8`) and writes `Saved Games\Week <+0x2594 + 1>.011` in
/// an even week (`+0x2594`), `.012` in an odd one; nothing (`Ok(None)`) in a game started from a tutorial (game
/// `+0x2EC2`, `World::tutorial`). The multiplayer names (0x46C4F0) do not apply. Here the front end's own `Saved Games` folder in the current directory (as the
/// organiser's Save), and nothing is deleted when that folder is the install's (it stays read-only). Deviation, as
/// the organiser's Save: the Rust weekly turn runs the week processing before the organiser, so the file holds the
/// world after it (the original saves before `Gang_human_turn` / `Gang_ai_turn`, save_pairs.md).
pub(crate) fn autosave(s: &mut Session) -> Result<Option<PathBuf>, String> {
    if s.world.tutorial {
        return Ok(None);
    }
    let week = s.world.week();
    let slot = if week & 1 == 0 { 11 } else { 12 };
    write_game_slot(s, slot, &format!("Week {}", week + 1)).map(Some)
}

/// An interrupted rename can leave two names for a slot. The one displayed
/// on the panel is not necessarily the one the player wants to replace.
fn previous_slot_file(dir: &std::path::Path, slot: usize) -> Result<Option<PathBuf>, String> {
    let mut files = try_files_in(dir, slot).map_err(|e| format!("{}: {e}", dir.display()))?.into_iter();
    let previous = files.next();
    if files.next().is_some() {
        return Err(format!("Multiple files use slot {slot}. Choose a different folder."));
    }
    Ok(previous)
}

fn default_slot_file(dir: &std::path::Path, slot: usize) -> Result<Option<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let own = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
    let install = org_art::game_dir().and_then(|g| g.path("Saved Games").canonicalize().ok());
    if install.as_ref() == Some(&own) {
        return Err("Cannot save in the installation folder.".into());
    }
    previous_slot_file(dir, slot)
}

/// Leave the old slot in place until the new file has been written. The atomic
/// writer handles the destination itself, including its backup. A case-only
/// rename on Windows can refer to that same file.
fn write_slot_bytes(out: &std::path::Path, previous: Option<PathBuf>, bytes: &[u8]) -> Result<(), String> {
    let exists = out.try_exists().map_err(|e| format!("{}: {e}", out.display()))?;
    let replaced = previous.filter(|path| path != out && !exists);
    if let Some(path) = &replaced {
        crate::save_out::backup_before_removal(path)?;
    }
    crate::save_out::write_atomic(out, bytes)?;
    if let Some(path) = replaced {
        if let Err(e) = std::fs::remove_file(&path) {
            if e.kind() == std::io::ErrorKind::NotFound {
                return Ok(());
            }
            // A locked old name would leave two choices for one slot. Roll
            // back only our new file while the previous one is still there.
            if path.is_file() && std::fs::read(out).is_ok_and(|v| v == bytes) {
                std::fs::remove_file(out).map_err(|err| format!("{}: {e}, {}: {err}", path.display(), out.display()))?;
            }
            return Err(format!("{}: {e}", path.display()));
        }
    }
    Ok(())
}

/// The files `*.0<slot>` of one folder.
fn files_in(d: &std::path::Path, slot: usize) -> Vec<PathBuf> {
    try_files_in(d, slot).unwrap_or_default()
}

/// The menu can tolerate a missing folder. A writer needs a complete slot listing.
fn try_files_in(d: &std::path::Path, slot: usize) -> std::io::Result<Vec<PathBuf>> {
    let ext = format!("0{slot}");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(d)? {
        let path = entry?.path();
        if path.extension().is_some_and(|x| x.eq_ignore_ascii_case(&ext)) {
            files.push(path);
        }
    }
    Ok(files)
}

/// Never claim a slot from a numeric extension alone. A tagged save can only
/// be replaced by its own mode, even if the two filenames are identical.
fn other_mode(previous: Option<&std::path::Path>, independent: bool) -> Result<bool, String> {
    let Some(path) = previous else { return Ok(false) };
    let unknown = || format!("Not replacing an unrecognised file: {}", path.display());
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) { return Err(unknown()); }
    Ok(crate::session::slot_mode(path).map_err(|_| unknown())?.is_some_and(|mode| mode != independent))
}

pub(super) const OTHER_MODE_SLOT: &str = "That slot belongs to the other game mode. Choose another slot.";

fn write_game_slot(s: &mut Session, slot: usize, name: &str) -> Result<PathBuf, String> {
    let mut dir = crate::session::save_dir();
    let independent = s.save_mode.independent;
    let mut previous = if crate::session::custom_saves() {
        if dir.canonicalize().as_deref().ok() != Some(dir.as_path()) {
            return Err("Save folder unavailable.".into());
        }
        previous_slot_file(&dir, slot)?
    } else {
        default_slot_file(&dir, slot)?
    };
    let weekly = crate::session::weekly_dir(&dir, independent);
    let separate = matches!(slot, 11 | 12) && weekly.try_exists().map_err(|e| e.to_string())?;
    if separate || other_mode(previous.as_deref(), independent)? {
        if !matches!(slot, 11 | 12) {
            return Err(OTHER_MODE_SLOT.into());
        }
        // Keep both slots and their Incident Books. A user-selected folder
        // must never redirect these writes through an existing directory link.
        let expected = crate::session::weekly_dir(&dir.canonicalize().map_err(|e| e.to_string())?, independent);
        std::fs::create_dir_all(&weekly).map_err(|e| e.to_string())?;
        if weekly.canonicalize().as_ref().ok() != Some(&expected) {
            return Err("Cannot save through a redirected weekly folder.".into());
        }
        dir = weekly;
        previous = previous_slot_file(&dir, slot)?;
        if other_mode(previous.as_deref(), independent)? {
            return Err("The weekly slot belongs to the other mode. Choose another save folder.".into());
        }
    }
    let out = dir.join(format!("{name}.0{slot}"));
    if out.parent() != Some(dir.as_path()) {
        return Err("Filename outside the selected folder.".into());
    }
    save_to(s, &out, previous)?;
    Ok(out)
}

/// The save files of a slot (`<name>.0<slot>`, the original's `%s\*.0%i`): the front end's own `Saved Games`
/// folder in the current directory first, then the install's.
fn slot_files_in(slot: usize, own: &std::path::Path, install: Option<&std::path::Path>) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if matches!(slot, 11 | 12) {
        let independent = org_art::game_dir().is_some_and(formats::GameDir::is_independent);
        files = files_in(&crate::session::weekly_dir(own, independent), slot);
    }
    files.extend(files_in(own, slot));
    if let Some(install) = install.filter(|install| *install != own) {
        files.extend(files_in(install, slot));
    }
    files
}

fn has_load_saves(own: &std::path::Path, install: Option<&std::path::Path>) -> bool {
    (1..=12).any(|slot| !slot_files_in(slot, own, install).is_empty())
}

fn load_button_state(own: &std::path::Path, install: Option<&std::path::Path>, selected: bool) -> usize {
    if has_load_saves(own, install) { usize::from(selected) } else { 2 }
}

pub(super) fn slot_files(slot: usize) -> Vec<PathBuf> {
    // a multiplayer game: the slots list the host's multiplayer checkpoints (never a save slot)
    if crate::multiplayer::window::active() {
        return crate::multiplayer::window::slot_files(slot);
    }
    let install = org_art::game_dir().and_then(crate::session::install_saves);
    slot_files_in(slot, &crate::session::save_dir(), install.as_deref())
}

/// 0x703F80's cut of trailing spaces from the name `+0x4240`: from the last character back while it is a space,
/// never the first one (the loop stops at index 1), so a name of spaces only leaves one space.
pub(super) fn trim_save_name(name: &str) -> String {
    let b: Vec<char> = name.chars().collect();
    let mut end = b.len();
    let mut i = b.len() as isize - 1;
    while i > 0 && b[i as usize] == ' ' {
        end = i as usize;
        i -= 1;
    }
    b[..end].iter().collect()
}

/// 0x703F80: replace the slot in the front end's own `Saved Games`. The game is
/// written as `Saved Games\<name>.0<slot>` (`name`: the Save panel's name, trailing spaces cut).
pub(super) fn save_slot(s: &mut Session, k: usize, name: &str) -> Result<PathBuf, String> {
    write_game_slot(s, k + 1, name)
}

impl Organiser {
    /// Button record (0x629870): sprite `normal` / `pressed` / `disabled` by state 0 / 1 / 2.
    pub(super) fn rec_btn(&mut self, f: &mut Frame, oa: &org_art::OrgArt, file: u8, sprites: [u16; 3], x: i32, y: i32, state: usize, what: Option<PgBtn>) {
        let (bx, by, bw, bh) = oa.draw_keyed(f, file, sprites[state.min(2)], sprites[0], self.ox + x, self.oy + y, &oa.rgb);
        // its record's tooltip (0x62A6C0, also when disabled)
        if let Some(r) = u8::try_from(sprites[0]).ok().and_then(|sp| org_rec::btn_at(file, sp, x, y)) {
            org_rec::tip_btn(f, r, (bx, by, bw, bh), self.ox, self.oy);
        }
        if let (Some(b), true) = (what, state != 2) {
            self.buttons.push((bx, by, bw, bh, Btn::Pg(b)));
        }
    }


    /// [`Self::rec_btn`] with the faces and the position taken from the button *record* of the resolution in use
    /// (`Org_draw_button_rec` 0x629870: `i16 x, i16 y, u8 file, u8 sprite for state 0 / 1 / 2`, and the 640 and 800
    /// sets are parallel tables, so the same record has its own face numbers and its own position per resolution).
    /// `faces` is the fallback for a record that is not in the index.
    pub(super) fn rec_btn_rec(&mut self, f: &mut Frame, oa: &org_art::OrgArt, file: u8, faces: [u16; 3], x: i32, y: i32, state: usize, what: Option<PgBtn>) {
        let rec = u8::try_from(faces[0]).ok().and_then(|sp| org_rec::btn_at(file, sp, x, y));
        let pairs = match rec {
            Some(r) => {
                let rec = if f.small { r.r640 } else { r.r800 };
                [u16::from(rec.sprite[0]), u16::from(rec.sprite[1]), u16::from(rec.sprite[2])]
            }
            None => faces,
        };
        let (bx, by, bw, bh) = oa.draw_keyed(f, file, pairs[state.min(2)], pairs[0], self.ox + x, self.oy + y, &oa.rgb);
        if let Some(r) = u8::try_from(faces[0]).ok().and_then(|sp| org_rec::btn_at(file, sp, x, y)) {
            org_rec::tip_btn(f, r, (bx, by, bw, bh), self.ox, self.oy);
        }
        if let (Some(b), true) = (what, state != 2) {
            self.buttons.push((bx, by, bw, bh, Btn::Pg(b)));
        }
    }

    pub(super) fn page_click(&mut self, s: &mut Session, b: PgBtn) -> Click {
        match b {
            PgBtn::Section(6) => {
                self.news.get_or_insert_with(Default::default).section = None;
            }
            PgBtn::Section(k) => {
                let n = self.news.get_or_insert_with(Default::default);
                n.section = Some(k);
                n.article = 0;
            }
            PgBtn::Article(d) => {
                if let Some(n) = &mut self.news {
                    let len = n.section.map_or(0, |k| n.pages[k].len());
                    n.article = (n.article as i32 + d).clamp(0, len.saturating_sub(1) as i32) as usize;
                }
            }
            PgBtn::GraphCat(c) => self.graph.cat = c,
            PgBtn::GraphBar(b) => self.graph.bar = b,
            PgBtn::GraphAll(a) => self.graph.all = a,
            // the City Plan spread's overlay group (0x5E52D0 → 0x4EBF00; ltmap.rs)
            PgBtn::MapOverlay(i) => self.overlay_press(s, i as u8, true),
            PgBtn::MapTool(2) => {
                if let (Some(v), Some(p)) = (&mut self.map.view, hq(s)) {
                    v.centre(p.0, p.1, &s.world);
                }
            }
            // 0x5E52D0 zone 0x30C: the plan's pick for the Rooftop View on / off (0x8000000, 0x2000000 / 0x4000000);
            // 0x30B ends it (0x4000000)
            PgBtn::MapTool(1) => self.plan_pick_toggle(true),
            PgBtn::MapTool(_) => self.ltmap.pick = None,
            PgBtn::MapClick => {}
            // 0x5E52D0 zone 0xAC: `Organiser_set_pages(1, 2)`, the previous left page `+0x11C` with the City Plan
            // on its right page (ltmap.rs `maps_close`)
            PgBtn::ClosePage => self.maps_close(s, 2),
            PgBtn::Screen(w, h) => self.opts.screen = Some((w, h)),
            PgBtn::OptPanel(p) => {
                // 0x5EC440: opening a panel resets the panel block first (0x703A20, which also closes the objectives
                // window); pressing the open one closes it
                let open = self.opts.panel != p;
                self.close_slot(confirm::Slot::H4290);
                self.opts.panel = if open { p } else { OptPanel::None };
                // 0x703A20 stops the Volume panel's test sound; 0x704990 places its knobs when it opens
                self.snd_panel(open && p == OptPanel::Volume);
                self.opts.slot = None;
                self.opts.edit = None;
                self.opts.name = None;
                // zone 0x8C: `Window_open` at the record `+0x1B4` rectangle, 0x704E30's text (OK), centred, not
                // draggable (`+0x2C` = 0)
                if open && p == OptPanel::Info {
                    self.graph_for(s);
                    let mut text = confirm::objectives_text(s, &self.graph_mem);
                    if org_art::game_dir().is_some_and(|g| g.is_independent()) {
                        let size = if s.world.map_size().is_large() { "Huge 80x64" } else { "Standard 40x32" };
                        text = format!("City seed: {} ({size})\n{text}", s.world.game.city.g_86d4);
                    }
                    self.open_box(confirm::Ask::Objectives, text, confirm::W_OBJ, 0, None);
                }
            }
            // the Save panel: `OrgOptions_save_slot` 0x703E70 (the name box, savename.rs); the Load panel 0x703B50
            PgBtn::Slot(k) => {
                // 0x5EBCF0: zones 0x6D.. take a used slot on the Load panel (`+0x4238` = 1, `+0x40D3 + k`), slots 0..9
                // on the Save panel (the two autosave slots cannot be saved into)
                let used = slot_files(k + 1).first().is_some();
                if (self.opts.panel == OptPanel::Load && !used) || (self.opts.panel == OptPanel::Save && k >= 10) {
                    return Click::None;
                }
                self.opts.slot = Some(k);
                if self.opts.panel == OptPanel::Save {
                    let used = slot_files(k + 1).first().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned());
                    self.opts.edit = Some(super::savename::SaveEdit::open(used.as_deref()));
                    self.opts.name = used;
                }
            }
            PgBtn::Reject => {
                self.opts.panel = OptPanel::None;
                self.opts.slot = None;
                self.opts.edit = None;
                self.opts.name = None;
            }
            // zone 0x67 (release 0x5EC440): Load asks the end-of-game confirmation first; Save
            // asks the overwrite confirmation on a used slot (`+0x413F + slot`, the
            // slot's name `+0x4178 + 4 slot`), else saves at once (0x703F60)
            PgBtn::Accept => {
                let Some(k) = self.opts.slot else { return Click::None };
                match self.opts.panel {
                    // Accept is off (`+0x41AF` = 2) on an empty slot until a name was typed
                    OptPanel::Save if self.opts.name.is_none() => {}
                    OptPanel::Save => match slot_files(k + 1).first().filter(|_| !crate::multiplayer::window::active()) {
                        Some(p) => {
                            let name = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            let text = format!("Do you really want to overwrite '{name}' with this game?");
                            self.open_box(confirm::Ask::Overwrite(k), text, confirm::W_LOAD, 4, None);
                        }
                        // 0x703F60: `+0x4238` = 5, the save two updates on
                        None => self.flow.work = Some((confirm::Job::Save(k), false)),
                    },
                    OptPanel::Load => self.open_box(confirm::Ask::Load(k), confirm::end_game_text(), confirm::W_LOAD, 4, None),
                    _ => {}
                }
            }
            // zones 0x6A / 0x6B / 0x6C (on the press, 0x5EBCF0): the "Do you really want to ...?" boxes at the
            // record `+0x13CC +0x8B2` (Yes / No, confirm.rs); Yes quits (0x704530), starts the new city (0x704570 ->
            // 0x7045F0) or restarts (0x704750 -> 0x7047D0)
            PgBtn::QuitGame => {
                self.opts.pressed[2] = true;
                self.open_box(confirm::Ask::Quit, confirm::quit_text(), confirm::W_QUIT, 4, None)
            }
            PgBtn::NewCity => {
                self.opts.pressed[1] = true;
                self.open_box(confirm::Ask::NewCity, confirm::new_city_text(), confirm::W_QUIT, 4, None)
            }
            PgBtn::Restart => {
                self.opts.pressed[0] = true;
                self.open_box(confirm::Ask::Restart, confirm::restart_text(), confirm::W_QUIT, 4, None)
            }
            PgBtn::Knob(_) | PgBtn::Mute(_) | PgBtn::TestSfx | PgBtn::CdMode(_) | PgBtn::CdAmbient(_) | PgBtn::CdTrack(_) => self.snd_click(b),
        }
        Click::None
    }

    /// Newspaper (0x477910).
    pub(super) fn newspaper(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let Some(oa) = org_art::get() else {
            f.text(art, self.l, self.t, "The newspaper needs the organiser art.");
            return;
        };
        if self.news.is_none() {
            self.news = Some(build_news(s, art, f.small));
        }
        let (ox, oy) = (self.ox, self.oy);
        oa.draw(f, NEWS1, 12, ox, oy + 43);
        oa.draw(f, NEWS1, 13, ox + 745, oy + 48);
        oa.draw(f, NEWS1, 11, ox + 57, oy + 575);
        // The newspaper's own streets button (+0x20: (747, 555), file 18 #27, zone 400).
        let face = 27 + u16::from(self.streets_state(art));
        let (bx, by, bw, bh) = oa.draw_keyed(f, NEWS, face, 27, ox + 747, oy + 555, &oa.rgb);
        self.buttons.push((bx, by, bw, bh, Btn::HitStreets));
        let n = self.news.take().unwrap();
        let counts: Vec<usize> = n.pages.iter().map(Vec::len).collect();
        let (section, article) = (n.section, n.article);
        // Section buttons (records +0x7E.. / +0x1AA..: (75 + 92 k, 120) file 18 #3k..): 2 = no articles.
        const BX: [i32; 7] = [75, 167, 258, 351, 443, 534, 626];
        for k in 0..7usize {
            let st = if k == 6 { usize::from(section.is_none()) } else if counts[k] == 0 { 2 } else { usize::from(section == Some(k)) };
            let base = 3 * k as u16;
            self.rec_btn(f, oa, NEWS, [base, base + 1, base + 2], BX[k], 120, st, Some(PgBtn::Section(k)));
        }
        match section {
            None => {
                // Front page (0x477910 with +0x3BAE = 1): the masthead +0x62 (64, 68) file 19 #(+0x3BC4) and
                // +0x70 (54, 100) #(4 + +0x3BC5), the paper's name in +0x4E (105, 60, 586×40).
                let p = &n.paper;
                let t = p.title.min(3);
                oa.draw(f, NEWS1, u16::from(t), ox + 64, oy + 68);
                oa.draw(f, NEWS1, 4 + [0u16, 1, 1, 0][usize::from(t)], ox + 54, oy + 100);
                // The five header texts are SP-font objects of 0x5FD8A0 (gfx::Sp), set by 0x596640's tail and
                // drawn in their own colours (records fg = bg = 0xFF): the name +0x3BB0 in SP_TITLE_FONT, centred.
                let name = sim::news::PAPER_NAMES[usize::from(t)];
                let title = NR_NAME.px(f, ox, oy);
                draw_news_title(f, art, &oa.rgb, name, title);
                // Headline +0x3BB4 (SP_HEADLINE_FONT, 0x629F40 centred) in +0xE6 (50, 199, 664×54) / sub-headline
                // +0x3BB8 (SP_LEADER_FONT) in +0xFA (50, 249, 664×30); with a portrait +0x10E (135, 199, 579×50)
                // / +0x122 (135, 249, 579×30) and the portrait at +0x136 (49, 202).
                let (hr, sr) = if p.portrait.is_some() { (NR_HEAD_P, NR_SUB_P) } else { (NR_HEAD, NR_SUB) };
                if let Some(h) = &p.headline {
                    let (hx, hy, hw) = hr.px(f, ox, oy);
                    SpText::new(art, Sp::Headline, h, hw, true).draw(f, art, Sp::Headline, &oa.rgb, (hx, hy));
                }
                let mut sub_h = 0;
                if let Some(sh) = &p.subheadline {
                    let (mut sx, mut sy, sw) = sr.px(f, ox, oy);
                    // 0x596640: the sub-headline is centred (0x629F40) when its layout height (0x6A36C0, at the
                    // width of +0xFA / +0x122) is one line (font +8), else set left (0x629EC0) in +0xFA, with a
                    // portrait too, and +0x3C6C = 1 (two lines) / 2 (more). The text object +0x3BB8 is made once
                    // (0x5FD8A0) and kept: the left set (0x6AECD0) keeps the centring offset +0x2C of the last
                    // centred sub-headline (0x6AEEB0), so a wrapped one is drawn that much to the right (run 33 G).
                    let (x, y, w) = NR_SUB.px(f, ox, oy);
                    let (mut st, wrapped) = sub_headline(art, sh, sw, w);
                    // Beside a portrait a wrapped sub-headline is drawn in +0x122 (left set from x 135, no kept
                    // offset), so the photo at (49, 202) does not cover its first words (run 79 l found this for the
                    // Fan edition; measured on the original's frame it holds for the vanilla page too: both of the
                    // shipped save's wrapped sub-headline lines start at x 136). Without a portrait it stays in
                    // +0xFA (x 50).
                    let beside = wrapped && p.portrait.is_some();
                    if beside {
                        st = SpText::portrait_subheadline(art, sh, sw);
                    } else if wrapped {
                        (sx, sy) = (x, y);
                    }
                    sub_h = st.height();
                    // +0x3C6C = 1 / 2: the brackets +0x166 / +0x16C ((44, 215) #14, (637, 213) #15) or +0x172 /
                    // +0x178 ((44, 243), (637, 243)), drawn before the texts.
                    match st.lines.len() {
                        0 | 1 => {}
                        2 => {
                            oa.draw(f, NEWS1, 14, ox + 44, oy + 215);
                            oa.draw(f, NEWS1, 15, ox + 637, oy + 213);
                        }
                        _ => {
                            oa.draw(f, NEWS1, 14, ox + 44, oy + 243);
                            oa.draw(f, NEWS1, 15, ox + 637, oy + 243);
                        }
                    }
                    st.draw(f, art, Sp::Leader, &oa.rgb, (sx, sy));
                }
                if let Some(pt) = &p.portrait {
                    self.faces.draw_news(f, &oa.rgb, &s.world, pt, ox + 49, oy + 202);
                }
                if p.victims.is_empty() {
                    // The article panel +0x140 (file 19 #7: a 509 x 384 printed article block, not a thin rule) at
                    // y = the sub-headline record's y (+0xFC = 249) + 3 + the sub-headline's height: measured on the
                    // original's own frame, (128, 310) with the two-line sub-headline (30 pixels), i.e. 249 + 3 + 30
                    // (the record's own y, 280, is its default, not the base).
                    news_rule(f, oa, (ox, oy), (249 + 3, 201 + 3), sub_h);
                }
                // The hate-victims banner: the eight portraits at +0x146 + 4 i ((178 + 110 i, 330) / (…, 470)).
                for (i, v) in p.victims.iter().take(8).enumerate() {
                    let (vx, vy) = (178 + 110 * (i as i32 % 4), 330 + 140 * (i as i32 / 4));
                    self.faces.draw_news(f, &oa.rgb, &s.world, v, ox + vx, oy + vy);
                }
            }
            Some(k) => {
                // Section title +0x3BBC (SP_TITLE_FONT, centred) in +0x190 (90, 60, 613, 50), rules / frames, the
                // article +0x3BC0 (SP_LEADER_FONT, left, 0x59EB90) in +0x21E (132, 216, 501, 300).
                let title = NR_SECTION.px(f, ox, oy);
                draw_news_title(f, art, &oa.rgb, SECTIONS[k], title);
                oa.draw(f, NEWS1, 6, ox + 56, oy + 98);
                oa.draw(f, NEWS1, 6, ox + 56, oy + 196);
                oa.draw(f, NEWS1, 8, ox + 45, oy + 219);
                oa.draw(f, NEWS1, 9, ox + 637, oy + 220);
                let a = n.pages[k].get(article).cloned().unwrap_or_default();
                let (ax, ay, aw) = NR_ARTICLE.px(f, ox, oy);
                let at = article_text(art, k, &a, aw);
                at.draw(f, art, Sp::Leader, &oa.rgb, (ax, ay));
                // The rule +0x140 (file 19 #7) under the article: y = +0x220 (216) + the article's height (0x6AF350).
                news_rule(f, oa, (ox, oy), (216, 177), at.height());
                let len = counts[k];
                // Previous / Next Article (637, 322) #21..23, (637, 427) #24..26.
                self.rec_btn(f, oa, NEWS, [21, 22, 23], 637, 322, if article == 0 { 2 } else { 0 }, Some(PgBtn::Article(-1)));
                self.rec_btn(f, oa, NEWS, [24, 25, 26], 637, 427, if article + 1 >= len { 2 } else { 0 }, Some(PgBtn::Article(1)));
            }
        }
        self.news = Some(n);
    }

    /// Graphs (0x477E70, data 0x440390, drawing 0x43E730). The plot itself is drawn by the front end inside the
    /// original's graph rectangle (record +0x3A), [`graph_draw`].
    pub(super) fn graphs(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let Some(oa) = org_art::get() else {
            f.text(art, self.l, self.t, "The graphs need the organiser art.");
            return;
        };
        let (ox, oy) = (self.ox, self.oy);
        oa.draw(f, GRAPH1, 0, ox + 54, oy + 47);
        // the history count of the copy (`Graph_prepare` sets `+0x3C7B` = 2 below 2 weeks)
        let weeks = self.graph_mem.first().copied().unwrap_or(0);
        let (cat, bar, all) = (self.graph.cat, self.graph.bar, self.graph.all);
        for k in 0..7usize {
            let b = 3 * k as u16;
            self.rec_btn(f, oa, GRAPH, [b, b + 1, b + 2], 159 + 44 * k as i32, 481, usize::from(cat == k), Some(PgBtn::GraphCat(k)));
        }
        // Line graph is disabled with fewer than 2 weeks (`+0x3C7B` = 2).
        let line_st = if weeks < 2 { 2 } else { usize::from(!bar) };
        self.rec_btn(f, oa, GRAPH, [21, 22, 23], 472, 481, line_st, Some(PgBtn::GraphBar(false)));
        self.rec_btn(f, oa, GRAPH, [24, 25, 26], 516, 481, usize::from(bar || weeks < 2), Some(PgBtn::GraphBar(true)));
        self.rec_btn(f, oa, GRAPH, [27, 28, 29], 560, 481, usize::from(!all), Some(PgBtn::GraphAll(false)));
        self.rec_btn(f, oa, GRAPH, [30, 31, 32], 604, 481, usize::from(all), Some(PgBtn::GraphAll(true)));
        let (_, title) = GRAPH_CATS[cat];
        let width = Frame::text_width(art, title);
        if art.print_ui {
            // The compact spread is inset differently and glyph advances are
            // physical pixels, unlike the mapped start of the text run.
            let width = if f.small { Frame::unmap(width, 0).0 } else { width };
            let centre = if f.small { 397 } else { 401 };
            let top = if f.small { 73 } else { 69 };
            f.text(art, ox + centre - width / 2, oy + top, title);
        } else {
            f.text(art, ox + 146 + (511 - width) / 2, oy + 70, title);
        }
        // Legend: the gangs' names in the boxes (74 + 167 c, 543) by gang colour (game +0x214 + slot).
        let w = &s.world;
        // Fan, more than four gangs (run 82 aa): two gangs per box, each half (80 x 27 inside the box's frame at
        // 70 + 167 c, 538) filled with its gang's colour and the name centred on it in the text ink
        let caption = |f: &mut Frame, x, width, name: &str| {
            // The printed swatch is 23 units high. Its caption uses physical
            // glyph advances even on the scaled-down spread.
            let mut span = Frame::text_width(art, name);
            if art.print_ui && f.small {
                span = Frame::unmap(span, 0).0;
            }
            let y = if art.print_ui { 542 } else { 546 };
            f.text(art, x + (width - span) / 2, oy + y, name);
        };
        if w.gang_count() > 4 {
            for g in 0..w.gang_count() {
                let gi = usize::from(sim::week::gang_data(w, g).gang_index).min(7);
                let x = ox + 70 + 167 * (gi / 2) as i32 + 82 * (gi % 2) as i32;
                if art.print_ui {
                    f.fill(x, oy + 540, 80, 23, oa.ink(super::gang_ink_index(w, gi)));
                } else {
                    f.fill(x, oy + 538, 80, 27, super::slot_ink_rgb(oa, crate::gang_colour::slot(w, gi)));
                }
                let name = super::gang_header(&sim::week::gang_data(w, g).f_2bc);
                let limit = if art.print_ui && f.small { f.map(76, 0).0 } else { 76 };
                let name = fit_text(art, &name, limit);
                caption(f, x, 80, &name);
            }
        } else {
            for (c, gang) in super::colour_gangs(w).into_iter().enumerate() {
                let Some(g) = gang.map(usize::from) else { continue };
                let x = ox + [74, 241, 408, 575][c];
                if art.print_ui {
                    // The whole tab in its gang's colour, as on the original page, its corners rounded off by two
                    // pixels. The same runtime index as the plotted bar or line.
                    let ink = oa.ink(super::gang_ink_index(w, g));
                    f.fill(x + 2, oy + 540, 149, 23, ink);
                    f.fill(x, oy + 542, 153, 19, ink);
                }
                // The gang's name: its short name `+0x2BC` ("F. Surname", as the Gangs page header 0x750E00; run 34,
                // before the boss's full name).
                let name = super::gang_header(&sim::week::gang_data(w, g).f_2bc);
                caption(f, x, 153, &name);
            }
        }
        // The plot: `Graph_draw` 0x43E730 on the graph surface `+0x3C98` (record `+0x3A`: 800 (100, 107) 600×329,
        // 640 (80, 86) 480×266, drawn unscaled), shown by 0x477E70 with the source colour key 0 (0x5CF050,
        // `BltFast` flags 0x11). The data is the organiser's copy of the opening (`Graph_prepare`, confirm.rs).
        let (sx, sy, sw, sh) = if f.small { (80, 86, 480, 266) } else { (ox + 100, oy + 107, 600, 329) };
        // the inks: 0x7AF9FC[game `+0x214 + (gang index & 3)`] (Fan, more than four gangs: every gang column,
        // slots 4..7 remapped, super::gang_ink_index)
        let gang_ink: Vec<u32> = (0..w.gang_bytes()).map(|g| if g < w.gangs.len() { u32::from(super::gang_ink_index(w, usize::from(sim::week::gang_data(w, g).gang_index))) } else { 0 }).collect();
        let me_ink = u32::from(super::gang_ink_index(w, s.player()));
        let gin = GraphIn { mem: &self.graph_mem, cat, bar, all, week: s.world.week() as i32, gang_ink, me_ink };
        let surf = graph_draw(&gin, &art.tip_font, sw, sh, org_art::game_dir().is_some_and(|g| g.is_independent()));
        let small = f.small;
        f.small = false;
        for y in 0..sh {
            for x in 0..sw {
                let p = surf.px[(y * sw + x) as usize];
                if p != 0 {
                    f.fill(sx + x, sy + y, 1, 1, oa.ink(p as u8));
                }
            }
        }
        f.small = small;
    }

    /// City Maps (pages (3, 2) then (2, 2)): the map view window (left page 2: record `+0x13D4`: (56, 51), 689×523;
    /// the right-page record `+0x13D0` (410, 51) 335×523 is used only while the left page is not 2) and the tool groups
    /// (746, 52) (City Plan, Rooftop View, Centre on HQ) and (747, 175) (the ten overlays), Close Page (718, 48).
    pub(super) fn city_maps(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        // the Rooftop spread (left page 4, 0x472ED0; ltmap.rs)
        if self.ltmap.spread {
            self.roof_page(f, art, s, true);
            self.spread_card(f, art, s);
            return;
        }
        let (ox, oy) = (self.ox, self.oy);
        let w = &s.world;
        // the window opens on the organiser's map point (the HQ at first; set_pages' slot 29, ltmap.rs)
        let v = self.plan_window(s, true, (ox + 56, oy + 51, 689, 523));
        // the organiser's layers (the job card's selection, the map marks; ltmap.rs `map_layers`)
        let layers = self.map_layers(w);
        if f.small {
            // 640 set: the map window in frame pixels (the plan draws its 32-pixel blocks unscaled).
            let sv = small_view(&v);
            f.small = false;
            plan::draw_layers(f, art, w, &sv, self.map.overlay, &layers);
            self.plan_label_draw(f, art, w, &sv, true);
            f.small = true;
        } else {
            plan::draw_layers(f, art, w, &v, self.map.overlay, &layers);
            // the Rooftop View pick's rectangle (0x4EE5B0) and the block label
            self.plan_pick_draw(f, art, true);
            self.plan_label_draw(f, art, w, &v, true);
        }
        self.plan_drawn(&v, super::ltmap::DRAWN_SPREAD);
        f.reset_clip();
        self.buttons.push((v.x, v.y, v.w, v.h, Btn::Pg(PgBtn::MapClick)));
        let Some(oa) = org_art::get() else { return };
        const LX: [i32; 10] = [4, 4, 4, 3, 3, 3, 3, 3, 3, 3];
        const LY: [i32; 10] = [10, 46, 82, 118, 154, 190, 226, 262, 298, 334];
        oa.draw(f, MAP, 0, ox + 746, oy + 52);
        let mut boxes = Vec::new();
        for i in 0..3usize {
            let (bx, by) = (ox + 746 + LX[i], oy + 52 + LY[i]);
            // 0x472C60's frames: City Plan always, Rooftop View while the pick is on
            if i == 0 || (i == 1 && self.ltmap.pick.is_some()) {
                oa.draw(f, MAP, 1 + i as u16, bx, by);
            }
            let r = oa.sprite(MAP, 1 + i as u16).map_or((bx, by, 30, 30), |sp| (bx + i32::from(sp.x), by + i32::from(sp.y), i32::from(sp.w), i32::from(sp.h)));
            self.buttons.push((r.0, r.1, r.2, r.3, Btn::Pg(PgBtn::MapTool(i))));
            boxes.push(r);
        }
        // the tool and overlay groups' tooltips (217.. / 220.., records `+0x13D4 + 8` / `+ 0x18`)
        if let Some(g) = org_rec::group_at(MAP, 0, 746, 52) {
            org_rec::tip_group(f, oa, &g, &boxes, ox, oy);
        }
        boxes.clear();
        oa.draw(f, MAP, 7, ox + 747, oy + 175);
        // run 77 g: the spread's hit test 0x58F5B0 gives the overlay group's item 1 (Lieutenant's Area) state 2 (no
        // zone) while the gang has no lieutenant (`+0x138` < 1) or a job card places an order (`+0x2E34`)
        let no_lts = s.world.obj(super::player_gang(s)).child_list("t1f_a").is_empty();
        let lt_area_off = no_lts || self.card_placing();
        // run 77 h: `Org_draw_map_left` 0x4049FD draws the group with the same state (item 1 = 2: its disabled face,
        // the group's disabled sprite + 1), before `Org_map_tool_state`'s pressed frames
        let disabled = org_rec::group_at(MAP, 7, 747, 175).map(|g| g.rec.r800.disabled);
        for i in 0..10usize {
            let (bx, by) = (ox + 747 + LX[i], oy + 175 + LY[i]);
            if let Some(d) = disabled.filter(|_| i == 1 && lt_area_off) {
                oa.draw(f, MAP, u16::from(d) + 1, bx, by);
            }
            // the pressed frame of every flag that is on (0x472C60)
            if plan::Overlay::ITEMS.get(i).is_some_and(|&o| self.map.overlay.has(o)) {
                oa.draw(f, MAP, 8 + i as u16, bx, by);
            }
            let r = oa.sprite(MAP, 8 + i as u16).map_or((bx, by, 30, 30), |sp| (bx + i32::from(sp.x), by + i32::from(sp.y), i32::from(sp.w), i32::from(sp.h)));
            if !(i == 1 && lt_area_off) {
                self.buttons.push((r.0, r.1, r.2, r.3, Btn::Pg(PgBtn::MapOverlay(i))));
            }
            boxes.push(r);
        }
        if let Some(g) = org_rec::group_at(MAP, 7, 747, 175) {
            org_rec::tip_group(f, oa, &g, &boxes, ox, oy);
        }
        let (bx, by, bw, bh) = oa.draw(f, org_art::file::LT_LEFT, 62, ox + 718, oy + 48);
        if let Some(r) = org_rec::btn_at(org_art::file::LT_LEFT, 62, 718, 48) {
            org_rec::tip_btn(f, r, (bx, by, bw, bh), ox, oy);
        }
        self.buttons.push((bx, by, bw, bh, Btn::Pg(PgBtn::ClosePage)));
        self.spread_card(f, art, s);
    }

    /// The job card on a map spread (0x46FAD0 cases 2 / 4: the spread's tool groups, `Org_draw_common_left` 0x471280,
    /// then `Org_draw_common_c` 0x4735E0 in the other pages' layout at (76, 76) over the map; run 77 f). The right
    /// page's map button keeps the card (`+0x2DCC`), whichever it is: the lawyer's (law_card.rs `law_card_shown`,
    /// with its cost panel), the accountant's Audit card or a lieutenant's job card (run 77 g, with the level / cost
    /// / front panels of 0x471280; the Recruit card's type group `+0x2BA` only on left page 3). The original has one
    /// card; the port keeps one per page, so the card of the page the spread came from (`+0x11C`) is the one shown.
    fn spread_card(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        if self.law_card_shown() {
            self.law_cost_panel(f, s);
            self.law_card_draw(f, art, s, true);
        } else if self.prev_left == Page::Accountant {
            if self.acc.card.is_some() {
                self.audit_card_draw(f, art, s, true);
            }
        } else if self.prev_left != Page::Lawyer && self.ord.open {
            self.card_panels_draw(f, art, s, true);
            self.jobcard_draw(f, art, s, true);
        }
    }

    /// `+0x2E34`: the job card shown places a new order (0x5B1D70 / 0x5B5340 set it, the viewing card 0x5B3440 and
    /// the close 0x5B1B60(0) clear it): the lieutenant's card, the accountant's Audit card or the lawyer's card of the
    /// page shown (on a map spread the one of `+0x11C`, [`Self::spread_card`]).
    pub(super) fn card_placing(&self) -> bool {
        let law = self.law_card_shown() && self.law.card.as_ref().is_some_and(|c| c.view.is_none());
        let acc_page = self.page == Page::Accountant || (self.page == Page::Maps && self.prev_left == Page::Accountant);
        let audit = acc_page && self.acc.card.as_ref().is_some_and(|c| c.view.is_none());
        let job = self.ord.open && self.ord.view.is_none() && !(self.page == Page::Maps && matches!(self.prev_left, Page::Accountant | Page::Lawyer));
        law || audit || job
    }

    /// A click inside the map view: with the Rooftop View pick on, the Rooftop spread centred on the pick's
    /// rectangle (message 0x16, ltmap.rs); else centre there.
    pub(super) fn map_click(&mut self, s: &mut Session, x: i32, y: i32) {
        let small = self.small;
        let frame = move |x: i32, y: i32| if small { ((x * 4).div_euclid(5), (y * 4).div_euclid(5)) } else { (x, y) };
        // run 77 g: the Rooftop View pick first. 0x4EC770 runs the pick (0x4EB9C0: the press sends message 0x16) while
        // `+0x128` is set and then neither the select press 0x4ED9B0 nor the drag 0x4ED310 (both need `+0x128` = 0),
        // so with the pick on a press opens the Rooftop View even with a job card's select mode
        if self.plan_pick_press(s, frame(x, y).0, frame(x, y).1, true) {
            self.law.drag = None;
            return;
        }
        // run 77 f: the lawyer's Employ Police card brought here from right page 2 (the window keeps select mode 3):
        // the release paints the dragged blocks (0x4ED4F0, law_card.rs `law_plan_click`), as on the right page
        if self.law_police_map() {
            let anchor = self.law.drag.take().map(|(ax, ay)| frame(ax, ay));
            let (fx, fy) = frame(x, y);
            self.law_plan_click(s, fx, fy, anchor, true);
            return;
        }
        // the job card's select modes on the spread's City Plan (cardsel.rs, ltmap.rs `card_plan_click`)
        let anchor = self.law.drag.take().map(|(ax, ay)| frame(ax, ay));
        let (fx, fy) = frame(x, y);
        if self.card_plan_click(s, fx, fy, anchor, true) {
            return;
        }
        // a plain press: the original (0x4EC770) only shows the block label (run 76 a); the Fan edition also centres
        // the plan on the pressed point (docs/fan_hires.md, front end only)
        if !self.fan {
            return;
        }
        if let Some(v) = &mut self.map.view {
            let hit = if small {
                let (fx, fy) = ((x * 4).div_euclid(5), (y * 4).div_euclid(5));
                small_view(v).to_plan(fx, fy)
            } else {
                v.to_plan(x, y)
            };
            if let Some((px, py)) = hit {
                v.centre(px, py, &s.world);
            }
        }
    }

    /// Game Options (0x4780F0).
    pub(super) fn options(&mut self, f: &mut Frame, art: &Art, s: &Session) {
        let Some(oa) = org_art::get() else {
            f.text(art, self.l, self.t, "The options need the organiser art.");
            return;
        };
        let (ox, oy) = (self.ox, self.oy);
        oa.draw(f, SAVE1, 0, ox + 55, oy + 48);
        let p = self.opts.panel;
        let independent = org_art::game_dir().is_some_and(|g| g.is_independent());
        let st = |on: bool| usize::from(on);
        self.rec_btn(f, oa, SAVE, [16, 17, 18], 655, 61, st(p == OptPanel::Save), Some(PgBtn::OptPanel(OptPanel::Save)));
        // No available saves: face 21 is the disabled face, matching the measured fresh organiser at 800 x 600 and
        // 1024 x 768 (0 page pixels differed); state 0 differed in 16,450 pixels in the button itself (ui-parity.md).
        // Populated state: original 0x703A20 sets +0x41AD to 2 only when save count +0x4228 is zero, otherwise 0.
        // Emulator checks with synthetic counts 0, 1 and 12 matched (docs/status/todo-verify.md); the folder tests
        // below check both install and user saves. This is state parity, not a populated screenshot comparison.
        // Its faces come from the button record of the resolution in use (`Org_draw_button_rec` 0x629870 reads the
        // record's sprite bytes and its position): the 640 set numbers the faces differently from the 800 set
        // (`rec_btn_rec`).
        let load_state = load_button_state(
            &crate::session::save_dir(),
            org_art::game_dir().and_then(crate::session::install_saves).as_deref(),
            p == OptPanel::Load,
        );
        self.rec_btn_rec(f, oa, SAVE, [19, 20, 21], 655, 287, load_state, Some(PgBtn::OptPanel(OptPanel::Load)));
        self.rec_btn(f, oa, SAVE, [42, 43, 42], 62, 513, st(p == OptPanel::Quit), Some(PgBtn::OptPanel(OptPanel::Quit)));
        self.rec_btn(f, oa, SAVE, [40, 41, 40], 309, 513, st(p == OptPanel::Volume), Some(PgBtn::OptPanel(OptPanel::Volume)));
        if !independent {
            self.rec_btn(f, oa, SAVE, [57, 58, 59], 555, 513, st(p == OptPanel::Cd), Some(PgBtn::OptPanel(OptPanel::Cd)));
        }
        // 0x703260 / 0x703A20: the objectives button's state `+0x428C` = 2 (disabled: drawn with face #66, no zone)
        // in a game started from a tutorial (game `+0x2EC2`), else 0 / 1 while its window is open
        let info = if s.world.tutorial { 2 } else { st(p == OptPanel::Info) };
        self.rec_btn(f, oa, SAVE, [64, 65, 66], 105, 96, info, Some(PgBtn::OptPanel(OptPanel::Info)));
        if self.screen_size {
            for (r, size) in crate::screen_size::draw(f, art, oa, (ox, oy), p == OptPanel::Screen) {
                let b = size.map_or(PgBtn::OptPanel(OptPanel::Screen), |(w, h)| PgBtn::Screen(w, h));
                self.buttons.push((r.0, r.1, r.2, r.3, Btn::Pg(b)));
            }
        }
        match p {
            OptPanel::Save | OptPanel::Load => {
                // The slot list (`Org_draw_options` 0x4780F0, records of `+0x1410`): the panel sprite `+0x136`, per slot
                // k the name text record `+0x1BC + 0x14 k` and the date record `+0x2AC + 0x14 k` (800: (187, 129 +
                // 26 k) 145 x 21 / (346, ..) 60 x 21; 640: (139, 90 + 22 k) 145 x 16 / (277, ..) 60 x 16) in the draw
                // mode `+0x422C + k`: 2 the chosen slot (0x703B50 / 0x703E70), 1 the hovered one (0x5EC440: on the
                // Load panel a used slot, on the Save panel slots 0..9), else 0; inks 21 / 181 / 3. The two records
                // are the slot's zones (0x62A800, 0x6D + k, edges included) while no slot is chosen (0x592450), 12
                // on the Load panel, 10 on the Save panel.
                let rec = SlotRecs::get();
                match rec {
                    Some(r) => {
                        org_rec::draw_spr(f, oa, r.list, 0, ox, oy);
                    }
                    None => {
                        oa.draw(f, SAVE, 26, ox + 112, oy + 74);
                    }
                }
                let save = p == OptPanel::Save;
                use crate::mainmenu::DateField;
                let field = if f.small { DateField::SmallSlot } else { DateField::Slot };
                // Leave out the extra pixel between glyphs to fit the column.
                let date_spacing = if independent { -1 } else { 0 };
                let mut selected_name = None;
                for k in 0..12usize {
                    let files = slot_files(k + 1);
                    // 0x703730: use the first file in the slot for both name and timestamp.
                    let name = files.first().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| formats::tables::ui_text::exe(0x7BD9FC).into());
                    let stamp = files.first()
                        .and_then(|p| std::fs::metadata(p).ok()?.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .and_then(|t| crate::mainmenu::save_stamp(t.as_secs(), independent, field));
                    let hover_ok = if save { k < 10 } else { !files.is_empty() };
                    let mode = if self.opts.slot == Some(k) {
                        2
                    } else if self.opts.hover == Some(k) && hover_ok {
                        1
                    } else {
                        0
                    };
                    // Keep the active Save row's hover and selection colours.
                    let muted = independent && files.is_empty() && mode == 0;
                    let prev = art.ink.get();
                    let (left, right, name_ink, date_ink) = match rec {
                        Some(r) => (
                            r.names[k].at(f, ox, oy), r.dates[k].at(f, ox, oy),
                            Some(oa.ink(r.names[k].r800.ink[mode].0)), Some(oa.ink(r.dates[k].r800.ink[mode].0)),
                        ),
                        None => {
                            let y = oy + 132 + 26 * k as i32;
                            ((ox + 191, y), (ox + 348, y), prev, prev)
                        }
                    };
                    let x = f.map(left.0, 0).0;
                    let date_x = f.map(right.0, 0).0;
                    let width = if let Some((date, time)) = stamp {
                        let (width, clock) = slot_columns(x, date_x, Frame::text_width(art, &time));
                        art.ink.set(date_ink);
                        f.text(art, if f.small { org_rec::virt_640(clock) } else { clock }, right.1, &time);
                        f.text_spaced(art, right.0, right.1, &date, date_spacing);
                        width
                    } else {
                        date_x - x - 4
                    };
                    if mode == 2 && !files.is_empty() {
                        selected_name = Some(name.clone());
                    }
                    let name = if files.is_empty() { name } else { slot_label(&name, width, |s| Frame::text_width(art, s)) };
                    art.ink.set(if muted { Some(0x65583E) } else { name_ink });
                    f.text(art, left.0, left.1, &name);
                    art.ink.set(prev);
                    let Some(r) = rec else {
                        self.buttons.push((ox + 185, oy + 128 + 26 * k as i32, 220, 22, Btn::Pg(PgBtn::Slot(k))));
                        continue;
                    };
                    if self.opts.slot.is_none() && (!save || k < 10) {
                        for t in [r.names[k], r.dates[k]] {
                            let z = slot_zone(f.small, t, ox, oy);
                            self.buttons.push((z.0, z.1, z.2, z.3, Btn::Pg(PgBtn::Slot(k))));
                            // its tooltip 458 "Game Slot" (0x62A800)
                            org_rec::tip_text(f, t, ox, oy);
                        }
                    }
                }
                // `Org_draw_options` 0x4780F0 with a slot chosen (`+0x41B4`): the Save panel's name card (`+0x142`: file
                // 22 #15 at (215, 167)) with the name box (savename.rs, record `+0x400`), or the Load panel's card
                // (`+0x13C`: #27) with the slot's name (text record `+0x39C`: (231, 214), colour 0x15); the slot's
                // number `+0x142 + 6 (slot + 1)` (#slot at (237, 175))
                if let Some(k) = self.opts.slot {
                    let save = self.opts.edit.is_some();
                    let card = oa.draw(f, SAVE, if save { 15 } else { 27 }, ox + 215, oy + 167);
                    oa.draw(f, SAVE, k as u16, ox + 237, oy + 175);
                    let at = |x8: i32, y8: i32, x6: i32, y6: i32| if f.small { (crate::org_rec::virt_640(x6), crate::org_rec::virt_640(y6 - 3)) } else { (ox + x8, oy + y8) };
                    let (x, y) = at(if save { 227 } else { 231 }, 214, 196, 180);
                    if let Some(e) = &self.opts.edit {
                        e.draw(f, art, x, y, oa.ink(0x15));
                    }
                    if let Some(n) = selected_name {
                        let prev = art.ink.replace(Some(oa.ink(0x15)));
                        let width = f.map(card.0 + card.2, 0).0 - f.map(x, 0).0 - 16;
                        if !save {
                            f.text(art, x, y, &slot_label(&n, width, |s| Frame::text_width(art, s)));
                        }
                        if (save && n.chars().count() > super::savename::CAP) || Frame::text_width(art, &n) > width {
                            slot_caption(f, art, card, &n);
                        }
                        art.ink.set(prev);
                    }
                }
                if self.opts.slot.is_some() {
                    // Accept: `+0x41AF` = 2 (off) on an empty Save slot until a name was typed
                    let off = p == OptPanel::Save && self.opts.name.is_none();
                    self.rec_btn(f, oa, SAVE, [28, 30, 28], 432, 257, if off { 2 } else { 0 }, Some(PgBtn::Accept));
                    self.rec_btn(f, oa, SAVE, [29, 31, 29], 492, 257, 0, Some(PgBtn::Reject));
                }
            }
            OptPanel::Quit => {
                oa.draw(f, SAVE, 32, ox + 136, oy + 105);
                // records +0x5A (zone 0x6C, restart), +0x68 (0x6B, new city), +0x76 (0x6A, quit)
                // states `+0x424C` / `+0x424B` / `+0x424A`: 1 from the press until the box closes (`+0x14C0` = -1)
                let [r, n, q] = self.opts.pressed.map(usize::from);
                self.rec_btn(f, oa, SAVE, [34, 35, 34], 160, 127, r, Some(PgBtn::Restart));
                self.rec_btn(f, oa, SAVE, [36, 37, 36], 160, 230, n, Some(PgBtn::NewCity));
                self.rec_btn(f, oa, SAVE, [38, 39, 38], 160, 334, q, Some(PgBtn::QuitGame));
            }
            // the Volume panel (+0x196 #33, knobs, Mute SFX / Mute CD / Test SFX's) and the CD player panel (+0x1A8 #46:
            // Random / Continuous / Repeat Play, Ambient in City / in Gang Organizer, the four track rows): soundopts.rs
            OptPanel::Volume => self.snd_draw_volume(f, oa, !independent),
            OptPanel::Cd => self.snd_draw_cd(f, art, oa),
            OptPanel::Info | OptPanel::Screen | OptPanel::None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imported_slot_label_leaves_the_time_and_date_clear() {
        let measure = |s: &str| s.chars().map(|c| match c { '.' => 2, 'W' => 9, _ => 5 }).sum::<i32>();
        let stem = "WéW extra";
        assert_eq!(slot_label(stem, 20, measure), "Wé...");
        assert_eq!(slot_label(stem, measure(stem), measure), stem);
        assert_eq!(slot_label(stem, 5, measure), "");
        for (left, date) in [(139, 277), (187, 346)] {
            let time = measure("23:59");
            let (width, clock) = slot_columns(left, date, time);
            let label = slot_label(&stem.repeat(6), width, measure);
            assert!(label.ends_with("..."));
            assert!(left + measure(&label) < clock);
            assert!(clock + time < date);
        }
    }

    #[test]
    fn crime_addresses_wrap_before_the_street_name() {
        let glyph = formats::spr::Sprite { w: 5, h: 1, x: 0, y: 0, frame_w: 5, frame_h: 1, pixels: vec![1; 5] };
        let font = vec![glyph; 256];
        for street in ["Bee St", "Bee Rd,", "Bee Ave"] {
            let text = format!("near {street}");
            let lines = crime_lines(&font, &text, 48);
            assert_eq!(lines.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["near", street]);
        }
    }

    #[test]
    fn independent_lines_show_every_tied_ink() {
        let mut mem = vec![7; 1 + 7 * confirm::graph_stride(4)];
        mem[0] = 3;
        let mut g = GraphIn { mem: &mem, cat: 0, bar: false, all: true, week: 3, gang_ink: vec![2, 3, 4, 5], me_ink: 2 };
        let draw = |g: &GraphIn, independent| graph_draw(g, &[], 480, 266, independent).px;
        let legacy = draw(&g, false);
        let marked = draw(&g, true);
        for ink in 2..5 {
            assert!(!legacy.contains(&ink));
            assert_eq!(marked.iter().filter(|&&p| p == ink).count(), 3 * 4 * 7);
        }
        g.all = false;
        assert_eq!(draw(&g, false), draw(&g, true));
        g.all = true;
        g.bar = true;
        assert_eq!(draw(&g, false), draw(&g, true));
    }

    /// The compact (640 x 480) streets button answers where the original's `Organiser_hit_button` 0x62A6C0 does: the
    /// mouse inside the box of the 640 record's first face (record position + sprite offset, sprite size) and on one of
    /// its opaque pixels (0x6A1420). Positions are read from the install at run time. Skipped without the install.
    #[test]
    fn compact_streets_button_hits_like_the_original() {
        let Some(g) = formats::test_game_dir() else { return };
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let Ok(art) = Art::load(&g) else { return };
        let Ok(s) = crate::session::Session::new_game(&g, "Scene1.dat") else { return };
        let mut f = Frame::new(640, 480);
        let mut o = Organiser::new();
        o.draw(&mut f, &art, &s);
        o.draw(&mut f, &art, &s);
        let (Some(c), Some(oa)) = (crate::org_rec::common(), org_art::get()) else { return };
        if !o.small {
            eprintln!("skipped: no 640 organiser art");
            return;
        }
        let r = c.streets.r640;
        let sp = oa.sprite(r.b4, u16::from(r.sprite[0])).expect("the streets face");
        let (x0, y0, w, h) = (r.x + i32::from(sp.x), r.y + i32::from(sp.y), i32::from(sp.w), i32::from(sp.h));
        // `Organiser_hit_regions` 0x58F100 tests this button before the page's records: the lieutenant map's overlay
        // group overlaps its top at 640 and must not take those pixels
        let (mut hits, mut rows) = (0, std::collections::BTreeSet::new());
        for y in y0 - 8..480 {
            for x in x0 - 8..640 {
                let inside = x >= x0 && y >= y0 && x < x0 + w && y < y0 + h;
                let opaque = inside && sp.pixels[((y - y0) * w + x - x0) as usize] != 0;
                let hit = o.hit(x, y);
                assert_eq!(hit == Some(Btn::HitStreets), opaque, "({x}, {y}): {hit:?}");
                if opaque {
                    hits += 1;
                    rows.insert(y);
                }
            }
        }
        assert!(hits > 0);
        println!("compact streets button: box y {y0}..{}, answering rows {:?}..{:?}", y0 + h - 1, rows.first(), rows.last());
    }

    #[test]
    fn default_slot_survives_a_failed_replacement_and_rotates_on_retry() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("slot-write-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for (slot, old, next) in [
            (12, "current.012", "current.012"),
            (11, "prior.011", "later.011"),
            (3, "manual.03", "renamed.03"),
            (4, "mixed.04", "MIXED.04"),
        ] {
            let previous = dir.join(old);
            let out = dir.join(next);
            fs::write(&previous, b"old").unwrap();
            let block = dir.join(format!(".{next}.opengoc-part"));
            fs::create_dir(&block).unwrap();
            assert!(write_slot_bytes(&out, default_slot_file(&dir, slot).unwrap(), b"replacement").is_err());
            assert_eq!(fs::read(&previous).unwrap(), b"old");
            assert_eq!(files_in(&dir, slot).len(), 1);
            fs::remove_dir(&block).unwrap();
            write_slot_bytes(&out, default_slot_file(&dir, slot).unwrap(), b"replacement").unwrap();
            assert_eq!(fs::read(&out).unwrap(), b"replacement");
            assert_eq!(files_in(&dir, slot).len(), 1);
            fs::remove_file(out).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn refuse_to_guess_which_of_two_saves_to_replace() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("slot-duplicate-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let a = dir.join("first.03");
        let b = dir.join("second.03");
        fs::write(&a, b"one").unwrap();
        fs::write(&b, b"two").unwrap();
        // A regular file instead of a directory forces a listing error on every platform.
        assert!(previous_slot_file(&a, 3).is_err());
        assert!(default_slot_file(&dir, 3).is_err());
        assert_eq!(fs::read(&a).unwrap(), b"one");
        assert_eq!(fs::read(&b).unwrap(), b"two");
        fs::remove_file(a).unwrap();
        fs::remove_file(b).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn locked_slot_cannot_leave_a_second_name() {
        use std::fs;
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("slot-lock-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let old = dir.join("first.01");
        let out = dir.join("second.01");
        fs::write(&old, b"original").unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(1).open(&old).unwrap();
        assert!(write_slot_bytes(&out, Some(old.clone()), b"new").is_err());
        assert_eq!(fs::read(&old).unwrap(), b"original");
        assert!(!out.exists());
        drop(lock);
        fs::remove_file(old).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn save_folder_isolates_manual_weekly_and_hall_files() {
        // The directory is a process-wide launch setting. Run the round trip in its own
        // test process so the other tests never see it, even with multiple test threads.
        let Some(g) = formats::test_game_dir() else { return };
        if std::env::var_os("OPENGOC_TEST_SAVE_CHILD").is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .arg("save_folder_isolates_manual_weekly_and_hall_files")
                .env("OPENGOC_TEST_SAVE_CHILD", "1")
                .status().unwrap();
            assert!(status.success());
            return;
        }
        let root = std::env::temp_dir().join(format!("opengoc save round trip {}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        crate::fixes::init(&["game".into(), "--original-bugs".into()], crate::edition::Edition::Legacy);
        crate::session::configure_save_dir(&g, root.to_str().unwrap()).unwrap();
        let dir = root.canonicalize().unwrap();
        assert!(crate::mainmenu::scan_saves(&g).is_empty());
        assert_eq!(crate::hof::own_path().parent(), Some(dir.as_path()));
        crate::hof::Table::defaults(&g).save().unwrap();
        assert!(crate::hof::own_path().is_file());
        let table = formats::tables::Tables::load(&g).unwrap();
        let mut s = Session::new_game(&g, &table.scenarios[0].file).unwrap();
        let manual = save_slot(&mut s, 0, "test").unwrap();
        assert_eq!(manual, dir.join("test.01"));
        assert_eq!(slot_files(1), [manual.clone()]);
        assert_eq!(crate::session::find_save(&g, "test.01"), Some(manual));
        let mut s = Session::load(&g, "test.01").unwrap();
        // With original behaviour, an unmarked slot 11 alone cannot enable Continue.
        let expected = crate::save_out::file_bytes_copy(&s).unwrap();
        let chunks = formats::chunks::load_packed(&expected).unwrap();
        let legacy = formats::save::write::write_packed_fan(&chunks, None).unwrap();
        let first = dir.join("older.011");
        let second = dir.join("older.012");
        std::fs::write(&first, &legacy).unwrap();
        assert!(crate::mainmenu::Menu::new(&g).continue_save().is_none());
        std::fs::write(&second, &legacy).unwrap();
        assert_eq!(crate::mainmenu::Menu::new(&g).continue_save().unwrap().file, second);
        let unused = if s.world.week() & 1 == 0 { second } else { first };
        std::fs::remove_file(unused).unwrap();
        let weekly = autosave(&mut s).unwrap().unwrap();
        assert!(std::fs::read(&weekly).unwrap() == expected, "the slot check changed the save bytes");
        assert_eq!(weekly.parent(), Some(dir.as_path()));
        assert_eq!(crate::mainmenu::scan_saves(&g).len(), 2);
        let part = dir.join(".new.01.opengoc-part");
        std::fs::write(&part, b"keep").unwrap();
        assert!(save_slot(&mut s, 0, "new").is_err());
        assert_eq!(std::fs::read(&part).unwrap(), b"keep");
        assert!(dir.join("test.01").exists());
        std::fs::remove_file(part).unwrap();
        assert!(save_slot(&mut s, 0, "../outside").is_err());
        let new = save_slot(&mut s, 0, "new").unwrap();
        assert_eq!(slot_files(1), [new]);
        let other = dir.join("notes.03");
        std::fs::write(&other, b"not a save").unwrap();
        assert!(save_slot(&mut s, 2, "test").is_err());
        assert_eq!(std::fs::read(other).unwrap(), b"not a save");
        // Change just the mode marker on a real session. These saves live in this child's folder.
        let before = std::fs::read(&weekly).unwrap();
        s.save_mode.independent = true;
        let separate = autosave(&mut s).unwrap().unwrap();
        assert_ne!(separate, weekly, "the other mode still needs its weekly slot");
        assert_eq!(std::fs::read(&weekly).unwrap(), before);
        let pack = formats::GameDir::new(&dir).with_pack(&dir, true).with_independent(vec![]);
        let selected = |source: &formats::GameDir| crate::mainmenu::scan_saves(source).into_iter().find(|e| e.slot >= 11).unwrap().file;
        assert_eq!(selected(&pack), separate);
        assert_eq!(selected(&g), weekly);
        assert_eq!(crate::session::find_save(&pack, separate.file_name().unwrap().to_str().unwrap()), Some(separate.clone()));
        assert_eq!(autosave(&mut s).unwrap().unwrap(), separate);
        let manual = dir.join("new.01");
        let original = std::fs::read(&manual).unwrap();
        let mut organiser = Organiser::open();
        organiser.opts.name = Some("different".into());
        organiser.save_slot(&mut s, 0);
        assert_eq!(organiser.box_text(), Some(OTHER_MODE_SLOT));
        assert_eq!(std::fs::read(&manual).unwrap(), original);
        s.save_mode.independent = false;
        assert_eq!(autosave(&mut s).unwrap().unwrap(), weekly);
        assert!(Session::load(&g, &weekly.to_string_lossy()).is_ok());
        assert_eq!(Session::load(&g, &separate.to_string_lossy()).err().as_deref(), Some(formats::save::mode::NEED_INDEPENDENT));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn load_panel_uses_install_and_user_saves_and_disables_only_when_both_are_empty() {
        let root = std::env::temp_dir().join(format!("opengoc-load-slots-{}", std::process::id()));
        let own = root.join("user").join("Saved Games");
        let install = root.join("install").join("Saved Games");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::create_dir_all(&install).unwrap();

        let installed_save = install.join("Installed.01");
        std::fs::write(&installed_save, b"test fixture").unwrap();
        assert!(has_load_saves(&own, Some(&install)), "an install save enables Load Game");
        assert_eq!(load_button_state(&own, Some(&install), false), 0, "installed save draws enabled face");
        assert_eq!(load_button_state(&own, Some(&install), true), 1, "the enabled button shows pressed when selected");
        assert_eq!(slot_files_in(1, &own, Some(&install)), [installed_save.clone()]);

        let own_save = own.join("Player.05");
        std::fs::write(&own_save, b"test fixture").unwrap();
        assert_eq!(slot_files_in(5, &own, Some(&install)), [own_save.clone()], "OpenGOC saves are listed too");
        assert!(has_load_saves(&own, Some(&install)));
        assert_eq!(load_button_state(&own, Some(&install), false), 0, "OpenGOC save also enables Load Game");

        std::fs::remove_file(installed_save).unwrap();
        std::fs::remove_file(own_save).unwrap();
        assert!(!has_load_saves(&own, Some(&install)), "empty user and install folders disable Load Game");
        assert_eq!(load_button_state(&own, Some(&install), false), 2, "empty folders draw disabled face");
        let _ = std::fs::remove_dir_all(root);
    }

    /// Prints the Options page's button records in both record sets (a measuring aid).
    /// `cargo test --release -- --ignored print_btn_records --nocapture`.
    #[test]
    #[ignore]
    fn print_btn_records() {
        let dir = std::env::var("OPENGOC_GAME_DIR").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").to_string());
        let Some(g) = formats::GameDir::locate(&["--game-dir".into(), dir]).ok() else { return };
        if !g.has_executable() {
            println!("no game dir");
            return;
        }
        org_art::init(&g);
        println!("select(640,480) = {}", org_art::select(640, 480));
        if let Some(oa) = org_art::get() {
            if let Some(r) = oa.rec640.as_ref() {
                for sp in [19u16, 20, 21] {
                    println!("rec640.get(22, {}, 655, 287) = {:?}", sp, r.get(22, sp, 655, 287));
                }
            } else {
                println!("no rec640 (800 art)");
            }
        }
        for (x, y, sp) in [(655, 61, 16u8), (655, 287, 19), (62, 513, 42), (309, 513, 40), (555, 513, 57), (105, 96, 64)] {
            match org_rec::btn_at(22, sp, x, y) {
                Some(r) => println!("({},{}) sprite {}: 800 {:?} 640 {:?}", x, y, sp, r.r800.sprite, r.r640.sprite),
                None => println!("({},{}) sprite {}: no record", x, y, sp),
            }
        }
    }




    /// Dumps the organiser art's sprites of a few files to the temp dir, one PNG per (file, sprite) with its size and
    /// offset in the file name, so a person can match them against the original's own frame (a measuring aid; the
    /// pictures are the game's art and stay outside the repo).
    /// `cargo test --release -- --ignored dump_org_sprites --nocapture`.
    #[test]
    #[ignore]
    fn dump_org_sprites() {
        // The install (its .spr files and exe) from OPENGOC_GAME_DIR, else the repo's re/original copy.
        let dir = std::env::var("OPENGOC_GAME_DIR").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").to_string());
        let Some(g) = formats::GameDir::locate(&["--game-dir".into(), dir]).ok() else { return };
        if !g.has_executable() {
            println!("no game dir");
            return;
        }
        org_art::init(&g);
        // Both art sets: the 640 bank's sprite numbering is not the 800 one for every group item (the tab strip's
        // lit tab is a different index there), so both are written (`orgspr` / `orgspr640`).
        for small in [false, true] {
            org_art::select(if small { 640 } else { 800 }, if small { 480 } else { 600 });
            let Some(oa) = org_art::get() else { continue };
            let out = std::env::temp_dir().join(if small { "orgspr640" } else { "orgspr" });
            let _ = std::fs::create_dir_all(&out);
            for file in [0u8, 1, 2, 3, 10, 12, 18, 19, 22, 24, 25, 26] {
                for idx in 0..280u16 {
                    let Some(s) = oa.sprite(file, idx) else { continue };
                    let (w, h) = (usize::from(s.w as u16), usize::from(s.h as u16));
                    let mut rgb = vec![0xff00ffu32; w * h];
                    for (i, v) in s.pixels.iter().enumerate() {
                        if *v != 0 {
                            rgb[i] = oa.ink(*v);
                        }
                    }
                    let png = platform::png::encode(&rgb, w, h);
                    let _ = std::fs::write(out.join(format!("f{file}_{idx}_{}x{}_at{}_{}.png", s.w, s.h, s.x, s.y)), png);
                }
            }
            println!("sprites written to {:?}", out);
        }
    }

    /// 0x440180 / 0x43FE60 steps (21 rows; Suspicion from 5) and 0x441110's thick line.
    #[test]
    fn graph_scale_steps() {
        assert_eq!(graph_scale(&[], 21, 0).0, 1);
        assert_eq!(graph_scale(&[], 21, 5).0, 5);
        assert_eq!(graph_scale(&[0, 0], 21, 0).0, 1);
        let (st, v) = graph_scale(&[62, 72], 21, 0);
        assert_eq!((st, v), (5, vec![62 * 128 / 5, 72 * 128 / 5]));
        assert_eq!(graph_scale(&[560_000, 10], 21, 0).0, 50_000);
        assert_eq!(graph_scale(&[-30, 10], 21, 0).0, 2);
        assert_eq!(graph_scale(&[3], 21, 5).0, 5);
        let mut g = Frame::new(8, 8);
        graph_line(&mut g, 7, (0, 5), (4, 5), 3);
        assert_eq!(g.px.iter().filter(|&&p| p == 7).count(), 12);
        graph_line(&mut g, 9, (6, 0), (6, 0), 1);
        assert!(!g.px.contains(&9));
    }

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, "Week 25.011")?))
    }

    #[test]
    fn restart_city_roster() {
        let Some(g) = formats::test_game_dir() else { return };
        let names = |s: &Session| (1..s.world.gangs.len()).map(|i| {
            let d = sim::week::gang_data(&s.world, i);
            (d.first_name, d.second_name, d.nick_name)
        }).collect::<Vec<_>>();
        let mut s = Session::new_city(&g, &Default::default(), &Default::default(), 41).unwrap();
        let first = names(&s);
        assert_eq!(first.len(), 3);
        let seed = s.world.rng.seed;
        let mut legacy = generated_city(&g, &mut s, seed, false).unwrap();
        assert_eq!(legacy.world.game.city.g_86d4, 41);
        assert!(first == names(&restart(&g, &mut legacy).unwrap()));
        let entered = s.world.names_used.tail.clone();
        let mut current = generated_city(&g, &mut s, seed, true).unwrap();
        assert_eq!(s.world.names_used.tail, entered);
        assert_eq!(current.world.game.city.g_86d4, seed);
        let opening = names(&current);
        assert!(opening != first);
        let pool = current.world.names_used.tail.clone();
        current.world.names_used.tail.fill(1);
        let again = generated_city(&g, &mut current, seed, true).unwrap();
        assert!(opening == names(&again));
        assert_eq!(again.world.names_used.tail, pool);
        assert_eq!(again.world.rng.seed, current.world.rng.seed);
    }

    /// `Game_load_dispatch` 0x7047D0 for a scenario game (the Options page's Restart / Load Scenario): launch
    /// `+0x30` set and game `+0x2EC2` clear means `Game_load` 0x450F80 of the launch file plus
    /// `Launch_apply_leaders` 0x669190, i.e. the scenario from its start — the same state a fresh front-end start of
    /// that scenario has (city, generator seed, objective text, leader record).
    #[test]
    fn restart_reloads_the_scenario_from_its_start() {
        let Some(g) = formats::test_game_dir().or_else(|| formats::GameDir::locate(&[]).ok()) else { return };
        if !g.has_executable() {
            return;
        }
        let Ok(tables) = formats::tables::Tables::load(&g) else { return };
        let Some(entry) = tables.scenarios.first() else { return };
        let leader = crate::setup::Leader::default();
        let Ok(mut s) = Session::new_game_with(&g, &entry.title, &leader) else { return };
        assert!(s.launch.file.is_some(), "the launch block names the scenario file ({} set)", entry.file);
        assert!(s.world.game.settings.objective.is_some(), "a scenario carries its objective text");
        let r = restart(&g, &mut s).expect("the scenario restarts");
        let fresh = Session::new_game_with(&g, &entry.title, &leader).expect("a fresh front-end start");
        assert_eq!(r.world.game.city.blocks, fresh.world.game.city.blocks, "the same city");
        assert_eq!(r.world.rng.seed, fresh.world.rng.seed, "the loader's generator state");
        assert_eq!(r.world.game.settings.objective, fresh.world.game.settings.objective, "the objective text");
        assert_eq!(r.launch.leader, fresh.launch.leader, "the launch leader record");
        assert!(!r.world.tutorial, "a scenario is not a tutorial");
    }

    #[test]
    fn scenario_restart_and_failed_load_keep_the_saved_rules() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let tables = formats::tables::Tables::load(&g).unwrap();
        let Some(entry) = tables.scenarios.first() else { return };
        let mut s = Session::new_game_with(&g, &entry.title, &crate::setup::Leader::default()).unwrap();
        // Synthetic saved choices. A separate rule lets us check the values and the presence of the record.
        s.world.city_rules = sim::city_rules::CityRules { no_tips: true, ..Default::default() };
        for recorded in [false, true] {
            s.saved_balance_rules = recorded;
            for next in [restart(&g, &mut s).unwrap(), load_fallback(&g, &s, true).unwrap()] {
                assert_eq!(next.world.city_rules, s.world.city_rules);
                assert_eq!(next.saved_balance_rules, recorded);
            }
        }
    }

    /// Run 35 A play-test: a game loaded from a slot and saved into the same slot under another name lost the slot
    /// (0x703F80 deletes the slot's old file first, and the writer read the loaded file again for its chunk list).
    /// The session keeps the chunk list it was loaded with: the save works with the loaded file gone, and loads.
    #[test]
    fn save_after_the_loaded_file_is_gone() {
        let Some(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok() else { return };
        let Some(src) = crate::session::find_save(&g, "Week 25.011") else { return };
        let dir = std::env::temp_dir().join(format!("gx_r35a_save_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join("Loaded.05");
        std::fs::copy(&src, &copy).unwrap();
        let mut s = Session::load(&g, &copy.to_string_lossy()).unwrap();
        std::fs::remove_file(&copy).unwrap();
        let out = dir.join("Other name.05");
        save_to(&mut s, &out, None).expect("save without the loaded file");
        let back = Session::load(&g, &out.to_string_lossy()).expect("the new save loads");
        assert_eq!(back.world.objects.len(), s.world.objects.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The newspaper's text records (member `+0x1408`, 0x7AE840 and its 640 twin) as read from the exe: positions,
    /// sizes and fg = bg = 0xFF (the own-colours path 0x6A2F60) in all three modes.
    #[test]
    fn news_records_from_exe() {
        let Some(game) = formats::test_game_dir() else { return };
        let Ok(exe) = game.read_executable() else { return };
        for r in [NR_NAME, NR_HEAD, NR_SUB, NR_HEAD_P, NR_SUB_P, NR_SECTION, NR_ARTICLE] {
            let p = org_rec::read(&exe, 0x7AE840, r.off, org_rec::TextRec::parse).unwrap();
            assert_eq!((p.r800.x, p.r800.y, p.r800.w, p.r800.h), r.r800, "{:#x}", r.off);
            assert_eq!((p.r640.x, p.r640.y, p.r640.w, p.r640.h), r.r640, "{:#x}", r.off);
            assert_eq!(p.r800.ink[0], (0xFF, 0xFF), "{:#x}", r.off);
        }
    }

    /// Run 33 play-test: the headline / sub-headline were drawn in the organiser text font. They are SP-font
    /// objects (0x5FD8A0): SP_HEADLINE_FONT / SP_LEADER_FONT with glyph spacing 0 (0x6A3310(0)), the headline
    /// centred in its record (0x6AEEB0) and drawn in the font's own colours (book palette).
    #[test]
    fn newspaper_headline_in_sp_font() {
        let Some((art, s)) = setup() else { return };
        let Some(oa) = org_art::get() else { return };
        let (g, sp) = art.sp(Sp::Headline);
        assert_eq!(sp, 0);
        assert!(!art.sp_fonts[0].is_empty() && art.sp_fonts[0][b'A' as usize].h != art.org_font[b'A' as usize].h);
        let t = SpText::new(&art, Sp::Headline, formats::tables::ui_text::exe(0x7A36A8), 664, true);
        let width = Frame::ctext_width_sp(g, 0, formats::tables::ui_text::exe(0x7A36A8));
        let sum: i32 = formats::tables::ui_text::exe(0x7A36A8).bytes().map(|b| if b == b' ' { 4 } else { i32::from(g[usize::from(b)].w) }).sum();
        assert_eq!(width, sum, "spacing 0");
        assert_eq!((t.lines.len(), t.dx), (1, (664 - width) / 2));
        // A headline wider than the record is set left from the record's x, wrapped.
        let long = "THE CITY'S GANGS GO TO WAR IN THE STREETS AND NOBODY KNOWS WHO WILL WIN THE FIGHT";
        let t = SpText::new(&art, Sp::Headline, long, 664, true);
        assert!(t.lines.len() > 1 && t.dx == 0);

        // The front page drawn: the headline box (50, 199, 664×54) holds only book-palette colours of the
        // headline font's pixels, and none of the organiser text ink.
        let mut o = Organiser::new();
        o.page = Page::News;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &s);
        let n = o.news.as_ref().unwrap();
        let Some(h) = n.paper.headline.clone() else { return };
        let mut blank = Frame::new(800, 600);
        let hr = if n.paper.portrait.is_some() { NR_HEAD_P } else { NR_HEAD };
        let (hx, hy, hw) = hr.px(&blank, 0, 0);
        let ht = SpText::new(&art, Sp::Headline, &h, hw, true);
        ht.draw(&mut blank, &art, Sp::Headline, &oa.rgb, (hx, hy));
        let mut drawn = 0;
        for y in hy..hy + ht.height() {
            for x in hx..hx + hw {
                let i = (y * 800 + x) as usize;
                if blank.px[i] != 0 {
                    assert_eq!(f.px[i], blank.px[i], "headline pixel at {x},{y}");
                    drawn += 1;
                }
            }
        }
        assert!(drawn > 200, "headline drawn ({drawn} pixels)");
    }

    /// `Org_draw_button_rec` 0x629870 draws from the bank of the record's file byte `+4` (Ghidra copy 17): the
    /// Recruit page's Hoods-tab button `+0x13FC +0x9A4` is file 2 #125 (it was drawn from file 0, which has no
    /// #125: nothing drawn, a 0×0 zone) and the accountant's Evade Tax `+0x13E8 +0xF6` file 13 #14.
    #[test]
    fn button_records_use_their_file() {
        let Some((_art, _s)) = setup() else { return };
        let (Some(oa), Some(rp), Some(acc)) = (org_art::get(), org_rec::recruit_page(), org_rec::accountant_card()) else { return };
        let mut f = Frame::new(800, 600);
        assert_eq!((rp.extra.r800.b4, rp.extra.r800.sprite[0]), (2, 125));
        let (_, _, w, h) = org_rec::draw_btn(&mut f, oa, rp.extra, 0, 0, 0);
        let sp = oa.sprite(2, 125).expect("file 2 #125");
        assert_eq!((w, h), (i32::from(sp.w), i32::from(sp.h)));
        assert!(w > 0 && h > 0);
        let tax = acc.buttons[3];
        assert_eq!((tax.r800.b4, tax.r800.sprite[0]), (13, 14));
        let (_, _, w, h) = org_rec::draw_btn(&mut f, oa, tax, 0, 0, 0);
        let sp = oa.sprite(13, 14).expect("file 13 #14");
        assert_eq!((w, h), (i32::from(sp.w), i32::from(sp.h)));
    }

    /// Run 33 play-test: the front end's own Recruit / Resources buttons (bottom of the right page) showed through
    /// under the Graphs legend, the Recruit page and the newspaper. They are gone (the original opens both pages
    /// from the report tab 5 and the Vehicles / Weapons items); the week / cash line is drawn over the page, on the
    /// Lieutenants / Recruit pages only.
    #[test]
    fn no_front_end_page_tabs() {
        let Some((art, s)) = setup() else { return };
        for p in [Page::Lieutenants, Page::Recruit, Page::Accountant, Page::Lawyer, Page::Resources, Page::Gangs, Page::News, Page::Graphs, Page::Maps, Page::Options] {
            let mut o = Organiser::new();
            o.page = p;
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, &s);
            assert!(
                !o.buttons.iter().any(|b| matches!(b.4, Btn::Page(Page::Recruit | Page::Resources))),
                "{p:?}: a Recruit / Resources button"
            );
        }
    }

    /// The options page in a tutorial (game `+0x2EC2`): the objectives button (record `+0x11E`, (105, 96)) is drawn
    /// with its disabled face #66 and gives no zone (0x703260 / 0x703A20 state `+0x428C` = 2, 0x62A6C0); in a saved
    /// game it is a button. The Quit panel's "new city" (0x7045F0) leaves for the Tutorials page (6) in a tutorial
    /// and is not ported elsewhere; "restart" (0x7047D0) loads the tutorial again with the flag set.
    #[test]
    fn options_in_a_tutorial() {
        let Some((art, saved)) = setup() else { return };
        let Some(g) = org_art::game_dir() else { return };
        let Some(oa) = org_art::get() else { return };
        let Ok(mut tut) = Session::new_tutorial(g, "Tutorial1.dat") else { return };
        assert!(tut.world.tutorial && tut.world.game.settings.objective.is_some());
        let info = |o: &Organiser| o.buttons.iter().any(|b| b.4 == Btn::Pg(PgBtn::OptPanel(OptPanel::Info)));
        let mut o = Organiser::new();
        o.page = Page::Options;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &saved);
        assert!(info(&o), "objectives button in a saved game");
        assert_eq!(new_city_choice(&saved), None);
        let mut o = Organiser::new();
        o.page = Page::Options;
        let mut f = Frame::new(800, 600);
        o.draw(&mut f, &art, &tut);
        assert!(!info(&o), "no zone in a tutorial");
        // the disabled face #66 at the record's place
        let mut want = Frame::new(800, 600);
        let (x, y, w, h) = oa.draw(&mut want, 22, 66, o.ox + 105, o.oy + 96);
        assert!(w > 0 && h > 0);
        for yy in y..y + h {
            for xx in x..x + w {
                let i = (yy * 800 + xx) as usize;
                if want.px[i] != 0 {
                    assert_eq!(f.px[i], want.px[i], "face #66 at {xx},{yy}");
                }
            }
        }
        assert_eq!(new_city_choice(&tut), Some(6));
        // the new-city confirmation box first; Yes leaves for the Tutorials page
        assert!(matches!(o.page_click(&mut tut, PgBtn::NewCity), Click::None));
        assert_eq!(o.box_text(), Some(confirm::new_city_text()));
        o.top_answer(&mut tut, 2);
        assert!(matches!(o.updates(&mut tut, 2), Click::FrontEnd(6)));
        tut.world.tutorial = false;
        assert_eq!(new_city_choice(&tut), Some(1), "a saved game of a tutorial: the Scenarios page");
        tut.world.tutorial = true;
        let week = tut.world.week();
        tut.world.values.g_505 = 0;
        o.page_click(&mut tut, PgBtn::Restart);
        assert_eq!(o.box_text(), Some(confirm::restart_text()));
        o.top_answer(&mut tut, 2);
        assert_eq!(o.box_text(), Some(confirm::regenerating_text()));
        o.updates(&mut tut, 2);
        // 0x7047D0 closes its status box; the new city's box (the Yes above left for the front end) is an orphan
        assert_eq!(o.box_texts(), vec![confirm::generating_text().to_string()]);
        assert!(o.msg.is_empty(), "{}", o.msg);
        assert_eq!(o.page, Page::News);
        assert!(tut.world.tutorial);
        assert_eq!(tut.world.week(), week);
        assert!(tut.launch_leader.is_some());
    }

    /// Run 33 G: at 640 the newspaper's rule is placed in 640 pixels (record (104, y of the 640 set) + the text height,
    /// which is in frame pixels), not at the 800 record y plus a 640 height.
    #[test]
    fn news_rule_at_640() {
        let Some(_) = setup() else { return };
        let oa = org_art::get().unwrap();
        let mut f = Frame::new(640, 480);
        f.small = true;
        // a 120-pixel text moves the rule 120 frame pixels down (before: 120 virtual = 96 frame pixels)
        let (top, low) = (news_rule(&mut f, oa, (0, 0), (216, 177), 0), news_rule(&mut f, oa, (0, 0), (216, 177), 120));
        assert_eq!(f.map(low.0, low.1).1 - f.map(top.0, top.1).1, 120);
        assert_eq!(f.map(top.0, top.1).0, f.map(top.0, top.1).0.clamp(103, 105));
        let mut f = Frame::new(800, 600);
        let (top, low) = (news_rule(&mut f, oa, (10, 10), (216, 177), 0), news_rule(&mut f, oa, (10, 10), (216, 177), 150));
        assert_eq!(low.1 - top.1, 150);
    }

    #[test]
    fn wrapped_portrait_subheadline_reflows_in_its_draw_box() {
        let Some(g) = formats::test_game_dir() else { return };
        let art = Art::load(&g).unwrap();
        let text = "ALPHA BRAVO CHARLIE DELTA ECHO FOXTROT GOLF HOTEL INDIA JULIET KILO LIMA ".repeat(3);
        let (font, spacing) = art.sp(Sp::Leader);
        for width in [NR_SUB_P.r800.2, NR_SUB_P.r640.2] {
            let st = SpText::portrait_subheadline(&art, &text, width);
            assert_eq!(st.lines, crate::gfx::flow_sp(font, spacing, &text, width));
            assert_eq!(st.dx, 0);
            assert!(st.lines.len() > 1);
            assert!(st.lines.iter().any(|(_, gap)| *gap > 0), "wrapped lines retain justification");
            assert_eq!(st.lines.last().unwrap().1, 0);
            assert_ne!(st.lines, SpText::new(&art, Sp::Leader, &text, width + 85, false).lines,
                "the wide constructor box is not the final drawing layout");
        }
    }

    /// Run 33 G: the sub-headline text object +0x3BB8 is kept between newspapers, and the left set 0x6AECD0 of a
    /// wrapped sub-headline keeps the centring offset +0x2C of the last one-line (centred, 0x6AEEB0) one.
    #[test]
    fn wrapped_subheadline_keeps_old_offset() {
        let Some((art, _)) = setup() else { return };
        let (short, _) = sub_headline(&art, "OUR OWN SAMPLE HEADLINE", 664, 664);
        assert!(short.dx > 0 && short.lines.len() == 1);
        let long = "CITY HALL CLAIMS THE MOB NOW HOLDS THE WHOLE OF THE WATERFRONT AND HALF OF THE NORTH SIDE TOO";
        let (wrapped, w) = sub_headline(&art, long, 664, 664);
        assert!(w && wrapped.lines.len() > 1);
        assert_eq!(wrapped.dx, short.dx, "the stale offset");
        // a new one-line sub-headline sets it afresh
        let (again, _) = sub_headline(&art, "AT LAST", 664, 664);
        assert!(again.dx > short.dx);
        assert_eq!(sub_headline(&art, long, 664, 664).0.dx, again.dx);
    }

    /// Run 33 G play-test: the Resources weapons page listed front-end vehicle rows ("Sedan x0/4 Return / Give") and
    /// gang-stock / black-market text buttons on its right page. Now the right page is the original's
    /// (0x4772B0): the weapon pool with Give per row and the black-market jump (zone 0x10B); the black market with
    /// the six weapons (0x101..0x106) and the pool jump (0x10C); a pressed weapon opens the price panel whose
    /// Accept Price buys one for the lieutenant and Reject Price closes it.
    #[test]
    fn resources_right_page_as_original() {
        let Some((art, mut s)) = setup() else { return };
        let mut o = Organiser::new();
        o.page = Page::Resources;
        let mut f = Frame::new(800, 600);
        let draw = |o: &mut Organiser, f: &mut Frame, s: &Session| o.draw(f, &art, s);
        let at = |o: &Organiser, b: Btn| o.buttons.iter().find(|r| r.4 == b).map(|r| (r.0 + r.2 / 2, r.1 + r.3 / 2));
        let press = |o: &mut Organiser, s: &mut Session, p: (i32, i32)| {
            o.click(s, p.0, p.1);
            o.release(s, p.0, p.1);
        };
        draw(&mut o, &mut f, &s);
        assert!(!o.buttons.iter().any(|b| matches!(b.4, Btn::Res(Res::VehicleIn(_) | Res::VehicleOut(_)))), "no vehicle rows in weapons mode");
        assert!(at(&o, Btn::Market(false)).is_none());
        // run 35 N2: Give is disabled (no hit) for a weapon the pool has none of (0x5304D0)
        let h0 = o.holder.unwrap();
        let g0 = s.world.obj(h0).owner.unwrap().0;
        let stocked = (0..6).filter(|&k| sim::resources::stock(&s.world, g0, k) > 0 && sim::resources::held(&s.world, h0, k) < 200).count();
        assert_eq!(o.buttons.iter().filter(|b| matches!(b.4, Btn::Res(Res::WeaponIn(_)))).count(), stocked);
        // The black-market jump button
        let m = at(&o, Btn::Market(true)).expect("the black market button");
        press(&mut o, &mut s, m);
        assert!(o.market);
        draw(&mut o, &mut f, &s);
        assert_eq!(o.buttons.iter().filter(|b| matches!(b.4, Btn::Res(Res::Pick(_)))).count(), 6);
        assert!(at(&o, Btn::Res(Res::Accept)).is_none(), "no price panel before an item is pressed");
        // the two pistols (weapon 0, $3000): the price panel, then Accept Price
        let h = o.holder.unwrap();
        let (cash, held) = (s.cash(), sim::resources::held(&s.world, h, 0));
        let p = at(&o, Btn::Res(Res::Pick(0))).unwrap();
        o.click(&mut s, p.0, p.1);
        assert_eq!(o.buy, Some(0));
        draw(&mut o, &mut f, &s);
        let b = at(&o, Btn::Res(Res::Accept)).unwrap();
        press(&mut o, &mut s, b);
        assert_eq!((s.cash(), sim::resources::held(&s.world, h, 0)), (cash - 3000, held + 1));
        draw(&mut o, &mut f, &s);
        let b = at(&o, Btn::Res(Res::Reject)).unwrap();
        press(&mut o, &mut s, b);
        assert_eq!(o.buy, None);
        // The pool jump button
        draw(&mut o, &mut f, &s);
        let b = at(&o, Btn::Market(false)).unwrap();
        press(&mut o, &mut s, b);
        assert!(!o.market);
    }

    /// Owner report (run 79 l): "x owns 10% of the city" put the portrait over the sub-headline. The original lays a
    /// wrapped sub-headline out left in +0xFA (x 50, 664 wide) also with a portrait (0x596640), so the photo at
    /// (49, 202) covers its first words in Legacy too (kept). Fan: the text stays in +0x122 beside the photo; the
    /// frames differ only from the headline down (the rule and the front page below follow the sub-headline height), and nothing of the Fan text lies left of x 135. Writes
    /// `news_portrait_{legacy,fan}.png` to the temp dir.
    #[test]
    fn wrapped_subheadline_beside_portrait() {
        let Some((art, s)) = setup() else { return };
        let boss = s.world.gangs[s.player()].boss;
        // a long name wraps the sub-headline at 579 (the shipped names give e.g. "BARTHOLOMEW `KNUCKLES' MACALLISTER")
        let name = "BARTHOLOMEW `KNUCKLES' MACALLISTER";
        let render = |fan: bool, sub: bool| {
            let mut o = Organiser::new();
            o.page = Page::News;
            o.fan = fan;
            let mut f = Frame::new(800, 600);
            o.draw(&mut f, &art, &s);
            let n = o.news.as_mut().unwrap();
            n.section = None;
            n.paper.headline = Some(formats::tables::ui_text::exe(0x7A34B4).into());
            n.paper.subheadline = sub.then(|| format!("CITY HALL CLAIMS \"{name} INFLUENCES 10% OF CITY\""));
            n.paper.portrait = Some(sim::news::Portrait::Person(boss));
            n.paper.victims.clear();
            o.draw(&mut f, &art, &s);
            f
        };
        let (legacy, fan, bare) = (render(false, true), render(true, true), render(true, false));
        assert_ne!(fan.px, bare.px);
        for (f, n) in [(&legacy, "legacy"), (&fan, "fan")] {
            let _ = std::fs::write(std::env::temp_dir().join(format!("news_portrait_{n}.png")), platform::png::encode(&f.px, 800, 600));
        }
        let (ox, oy) = (0, 0);
        let inside = |x: i32, y: i32| (ox..ox + 800).contains(&x) && y >= oy + 199;
        let mut differ = 0;
        for y in 0..600 {
            for x in 0..800 {
                let i = (y * 800 + x) as usize;
                if legacy.px[i] != fan.px[i] {
                    assert!(inside(x, y), "Fan differs outside the sub-headline at {x},{y}");
                    differ += 1;
                }
            }
        }
        assert!(differ > 100, "the Fan sub-headline is laid out beside the portrait ({differ} pixels)");
        // the Fan layout: wrapped in +0x122's 579 pixels, left set without the kept offset (from x 135)
        let sub = format!("CITY HALL CLAIMS \"{name} INFLUENCES 10% OF CITY\"");
        let st = SpText::new(&art, Sp::Leader, &sub, NR_SUB_P.r800.2, false);
        assert!(st.lines.len() > 1 && st.dx == 0);
        let _ = bare;
    }
}
