// SPDX-License-Identifier: GPL-3.0-or-later
//! The edition switch (docs/ROADMAP.md "two editions", docs/fan_hires.md).
//!
//! - **Legacy** (the default): the 1998 game, screens 640×480 / 800×600 / 1024×768 only (`--res 640|800|1024`
//!   or the main menu's Game Options choice).
//! - **Fan** (developer builds with the optional `fan-edition` feature only): `--edition fan` (or `--fan`, or `edition = "fan"` in `opengoc.toml` in the current directory).
//!   Run 70 i, first slice: `--res WxH` (for example `--res 1920x1080`) opens a screen of any size from 640×480 up
//!   to [`MAX`]; the street view and the City Plan show more of the city, the toolbars, clock and windows are
//!   placed from the screen size as the original places them, the organiser stays 800×600, centred. The
//!   simulation does not depend on the screen size (docs/fan_hires.md "What the screen feeds into the game").
//!
//! `--res WxH` without the Fan switch is refused (a warning on stderr, the screen stays 800×600), so a Legacy run
//! can never open a size the original did not have.
//!
//! Bug-fix defaults are controlled independently by the player's selected compatibility settings
//! (`--original-bugs` or `--keep-bug ID`); fixes.rs also accepts the legacy `--keep-bugs` alias.

/// The edition chosen for this run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edition {
    #[default]
    Legacy,
    #[cfg(feature = "fan-edition")]
    Fan,
}

/// The largest Fan screen (an 8K screen; bigger frames only cost time).
pub const MAX: (i32, i32) = (7680, 4320);
/// The smallest screen (the original's smallest mode).
pub const MIN: (i32, i32) = (640, 480);

impl Edition {
    pub fn is_fan(self) -> bool {
        self != Self::Legacy
    }

    /// Check explicit requests before opening the menu or locating any game files.
    pub fn from_args(args: &[String]) -> Result<Option<Self>, &'static str> {
        let mut choice = None;
        for (i, arg) in args.iter().enumerate() {
            let value = match arg.as_str() {
                "--edition" => args.get(i + 1).ok_or("--edition needs a value")?.as_str(),
                "--fan" => "fan",
                _ => match arg.strip_prefix("--edition=") {
                    Some(value) => value,
                    None => continue,
                },
            };
            choice = Some(if value.eq_ignore_ascii_case("legacy") {
                Self::Legacy
            } else if value.eq_ignore_ascii_case("fan") {
                #[cfg(not(feature = "fan-edition"))]
                return Err("This build has no Fan edition.");
                #[cfg(feature = "fan-edition")]
                Self::Fan
            } else {
                return Err("Unknown edition");
            });
        }
        Ok(choice)
    }

    pub fn saved(_toml: Option<&str>) -> Self {
        #[cfg(feature = "fan-edition")]
        if let Some(value) = _toml.into_iter().flat_map(str::lines)
            .filter_map(|line| line.split('#').next()?.split_once('='))
            .filter(|(key, _)| key.trim() == "edition")
            .map(|(_, value)| value.trim().trim_matches('"')).last()
        {
            if value.eq_ignore_ascii_case("fan") {
                return Self::Fan;
            }
        }
        Self::Legacy
    }

    /// The screen (frame) size for a `--res` value (or the menu's choice): exactly "640" / "800" / "1024" in both
    /// editions (the old table); "WxH" (any size, also "640x480") only in the Fan edition, clamped to
    /// [`MIN`]..[`MAX`]. Anything else (or nothing) is 800×600 as before. The second value is a warning for stderr.
    pub fn screen(self, res: Option<&str>) -> ((i32, i32), Option<String>) {
        let raw = res.unwrap_or("800");
        match raw {
            "640" => return ((640, 480), None),
            "1024" => return ((1024, 768), None),
            "800" => return ((800, 600), None),
            _ => {}
        }
        let v = raw.trim().to_ascii_lowercase();
        let wh = v.split_once('x').and_then(|(a, b)| Some((a.trim().parse::<i32>().ok()?, b.trim().parse::<i32>().ok()?)));
        match (wh, self) {
            #[cfg(feature = "fan-edition")]
            (Some((w, h)), Edition::Fan) => {
                let s = (w.clamp(MIN.0, MAX.0), h.clamp(MIN.1, MAX.1));
                (s, (s != (w, h)).then(|| format!("--res {w}x{h}: clamped to {}x{}", s.0, s.1)))
            }
            (Some(_), Edition::Legacy) => ((800, 600), Some(format!("--res {raw}: use --view-size for a larger view; using 800x600"))),
            (None, _) => ((800, 600), Some(format!("--res {raw}: unknown size; using 800x600"))),
        }
    }
}

/// The Fan edition's screen sizes of Game Options (run 71 b): the button right of the original three shows one of
/// these and steps to the next on every click. "Desktop" is the monitor's size ([`desktop_frame`]); the others are
/// common wide (and a few 16:10) monitor sizes. `res` is the `--res` value the choice stands for.
pub const FAN_SIZES: [(&str, &str); 13] = [
    ("Desktop", "desktop"),
    ("1280x720", "1280x720"),
    ("1280x800", "1280x800"),
    ("1366x768", "1366x768"),
    ("1440x900", "1440x900"),
    ("1600x900", "1600x900"),
    ("1680x1050", "1680x1050"),
    ("1920x1080", "1920x1080"),
    ("1920x1200", "1920x1200"),
    ("2560x1080", "2560x1080"),
    ("2560x1440", "2560x1440"),
    ("3440x1440", "3440x1440"),
    ("3840x2160", "3840x2160"),
];

/// The registry value (DWORD) in OpenGOC's own current-user key that keeps the Fan edition's screen choice:
/// bits 0..30 the size (1 = Desktop, else width << 16
/// | height), bit 31 set = the original three's choice (`DEFAULT_SCREENRES`) is in use. Missing: Desktop.
pub const VALUE_SCREEN: &str = "RS_SCREEN";

/// The Fan edition's screen choice in Game Options: `on` = a size of [`FAN_SIZES`] (index `pick`) is chosen, else
/// one of the original three (the set-up's `res`); `pick` is shown on the fourth button either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct FanScreen {
    pub on: bool,
    pub pick: usize,
}

impl FanScreen {
    /// The first-run choice (nothing stored): Desktop.
    pub const DEFAULT: FanScreen = FanScreen { on: true, pick: 0 };

    /// The button's text.
    pub fn label(self) -> &'static str {
        FAN_SIZES[self.pick.min(FAN_SIZES.len() - 1)].0
    }

    /// The `--res` value of the picked size ("desktop" or "WxH").
    pub fn res(self) -> &'static str {
        FAN_SIZES[self.pick.min(FAN_SIZES.len() - 1)].1
    }

    /// A click on the fourth button: chooses the shown size, or (already chosen) shows and chooses the next one.
    pub fn click(&mut self) {
        if self.on {
            self.pick = (self.pick + 1) % FAN_SIZES.len();
        }
        self.on = true;
    }

    /// The stored value ([`VALUE_SCREEN`]).
    pub fn code(self) -> u32 {
        let size = match self.res().split_once('x') {
            Some((w, h)) => w.parse::<u32>().unwrap_or(0) << 16 | h.parse::<u32>().unwrap_or(0),
            None => 1,
        };
        size | if self.on { 0 } else { 1 << 31 }
    }

    /// From the stored value; missing, or a size not in [`FAN_SIZES`]: [`FanScreen::DEFAULT`].
    pub fn from_code(v: Option<u32>) -> FanScreen {
        let Some(v) = v else { return FanScreen::DEFAULT };
        let size = v & 0x7FFF_FFFF;
        match (0..FAN_SIZES.len()).find(|&i| FanScreen { on: true, pick: i }.code() == size) {
            Some(pick) => FanScreen { on: v >> 31 == 0, pick },
            None => FanScreen::DEFAULT,
        }
    }
}

/// The Fan edition's "Desktop" frame for a monitor of `mw` x `mh` pixels at `dpi` (96 = 100 %): the monitor size
/// divided by the DPI scale rounded to a whole factor (100 / 125 %: 1, 150 .. 249 %: 2, ...), so the art keeps its
/// size on a high-DPI monitor and the frame fills the screen at a whole factor (exact in fullscreen with any scale
/// mode); at least [`MIN`], at most [`MAX`].
pub fn desktop_frame(mw: i32, mh: i32, dpi: u32) -> (i32, i32) {
    let k = ((dpi as i32 + 48) / 96).max(1);
    ((mw / k).clamp(MIN.0, MAX.0), (mh / k).clamp(MIN.1, MAX.1))
}

/// `--res desktop` (or the menu's Desktop) in the Fan edition: the `WxH` of [`desktop_frame`] for the monitor
/// `desktop()` reports (none: 1920x1080). Other values (and every Legacy value) are returned as they are.
pub fn resolve_desktop(edition: Edition, res: Option<String>, desktop: impl FnOnce() -> Option<(i32, i32, u32)>) -> Option<String> {
    match res {
        Some(r) if edition.is_fan() && r.trim().eq_ignore_ascii_case("desktop") => {
            let (w, h) = desktop().map_or((1920, 1080), |(w, h, dpi)| desktop_frame(w, h, dpi));
            Some(format!("{w}x{h}"))
        }
        r => r,
    }
}

/// Run 72 a: the Fan edition's UI scale. On a very big screen (2560×1440 and up) the original-size windows, toolbars
/// and text get small, so the game is drawn at a logical frame of the chosen size divided by a whole factor `k` and
/// the window shows it `k` times as big (the display scaling of platform::display does the enlarging). The street
/// view and the City Plan still show more of the city than 800×600 as long as the logical frame is at least
/// [`UI_BASE`].
///
/// - `Auto` (the default): the biggest `k` that keeps the logical frame at least 1280×720 ([`UI_BASE`]): 2× from
///   2560×1440, 3× from 3840×2160, 1× below (1920×1080 / 2 = 960×540 would show less than 800×600 in height).
/// - `X(n)`: `n`× (1 .. 4), less while the logical frame would be smaller than 1280×720 too (so 2× on 3840×2160 is
///   1920×1080; 2× on 1920×1080 stays 1×: use the 1280×720 size, which the display scaling enlarges, instead).
///
/// Every logical frame is thus at least 1280×720 (wider than 1024): the street view shows more of the city than
/// 800×600 both ways and hears from the 800×600 ear view (street.rs `StreetView::ear`), as every big Fan screen.
///
/// The factor only changes the frame size, which the simulation never reads (docs/fan_hires.md, `hires_tests`).
/// Legacy runs never use it (their sizes are at most 1024×768, and main applies it only in the Fan edition).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum UiScale {
    #[default]
    Auto,
    X(u8),
}

/// The smallest logical frame [`UiScale::Auto`] goes down to: 1280×720, more of the city than 800×600 both ways.
pub const UI_BASE: (i32, i32) = (1280, 720);

/// The registry value (DWORD, port subkey) of the Game Options UI scale button: 0 = Auto, n = n×. Missing: Auto.
pub const VALUE_UI_SCALE: &str = "RS_UI_SCALE";

/// The Game Options button's steps (a click shows the next one).
pub const UI_STEPS: [UiScale; 4] = [UiScale::Auto, UiScale::X(1), UiScale::X(2), UiScale::X(3)];

impl UiScale {
    /// The whole factor for a chosen screen of `w`×`h` (see the type's docs); at least 1.
    pub fn factor(self, w: i32, h: i32) -> i32 {
        match self {
            UiScale::Auto => (w / UI_BASE.0).min(h / UI_BASE.1).max(1),
            UiScale::X(n) => {
                let mut k = i32::from(n.clamp(1, 4));
                while k > 1 && (w / k < UI_BASE.0 || h / k < UI_BASE.1) {
                    k -= 1;
                }
                k
            }
        }
    }

    /// The logical frame for a chosen screen and the factor: `(w / k, h / k, k)`.
    pub fn logical(self, (w, h): (i32, i32)) -> ((i32, i32), i32) {
        let k = self.factor(w, h);
        ((w / k, h / k), k)
    }

    /// `auto`, `1` .. `4` (also `2x`).
    pub fn named(v: &str) -> Option<UiScale> {
        let v = v.trim().trim_matches('"').to_ascii_lowercase();
        if v == "auto" {
            return Some(UiScale::Auto);
        }
        match v.trim_end_matches('x').parse::<u8>() {
            Ok(n @ 1..=4) => Some(UiScale::X(n)),
            _ => None,
        }
    }

    /// `--ui-scale auto|1|2|3|4` (the last one wins), else `ui_scale = ...` in `opengoc.toml`; `None` when neither
    /// names one.
    pub fn parse(args: &[String], toml: Option<&str>) -> Option<UiScale> {
        let mut s = None;
        if let Some(t) = toml {
            for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
                if k.trim() == "ui_scale" {
                    s = UiScale::named(v).or(s);
                }
            }
        }
        for w in args.windows(2) {
            if w[0] == "--ui-scale" {
                s = UiScale::named(&w[1]).or(s);
            }
        }
        s
    }

    /// The [`VALUE_UI_SCALE`] code.
    pub fn code(self) -> u32 {
        match self {
            UiScale::Auto => 0,
            UiScale::X(n) => u32::from(n),
        }
    }

    /// From the stored value; missing or unknown: Auto.
    pub fn from_code(v: Option<u32>) -> UiScale {
        match v {
            Some(n @ 1..=4) => UiScale::X(n as u8),
            _ => UiScale::Auto,
        }
    }

    /// The Game Options button's text.
    pub fn label(self) -> &'static str {
        match self {
            UiScale::Auto => "UI Scale Auto",
            UiScale::X(1) => "UI Scale 1x",
            UiScale::X(2) => "UI Scale 2x",
            UiScale::X(3) => "UI Scale 3x",
            UiScale::X(_) => "UI Scale 4x",
        }
    }

    /// The next step of [`UI_STEPS`] (a button click).
    pub fn next(self) -> UiScale {
        let i = UI_STEPS.iter().position(|&s| s == self).unwrap_or(0);
        UI_STEPS[(i + 1) % UI_STEPS.len()]
    }
}

/// The edition of this run, for the Fan features drawn outside the start-up code (run 72 f: the organiser's business
/// sheet, docs/fan_business_sheet.md). Set once by `main` after the menu; Legacy until then (and in tests).
static RUNNING_FAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[allow(dead_code)]
pub fn set_running(e: Edition) {
    RUNNING_FAN.store(e.is_fan(), std::sync::atomic::Ordering::Relaxed);
}

/// This run is the Fan edition ([`set_running`]).
#[allow(dead_code)]
pub fn running_fan() -> bool {
    RUNNING_FAN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Fan edition rule (docs/fan_gang_difficulty.md, run 81 f): Game Options offers a difficulty per rival gang (and
/// saves keep it) in the Fan edition unless `--no-gang-difficulty` (or `gang_difficulty = false` in
/// `opengoc.toml`); never in the Legacy edition.
pub fn gang_difficulty_on(edition: Edition, args: &[String], toml: Option<&str>) -> bool {
    let off_in_file = toml.is_some_and(|t| {
        t.lines().filter_map(|l| l.split_once('=')).any(|(k, v)| k.trim() == "gang_difficulty" && v.trim().trim_matches('"').eq_ignore_ascii_case("false"))
    });
    edition.is_fan() && !off_in_file && !args.iter().any(|a| a == "--no-gang-difficulty")
}

/// Fan edition rule (docs/fan_orders_qol.md, run 82 m): the Collect protection card greys the blocks another
/// lieutenant's team already has a Collect protection order on (they cannot be selected) in the Fan edition unless
/// `--no-collect-taken` (or `collect_taken = false` in `opengoc.toml`); never in the Legacy edition.
pub fn collect_taken_on(edition: Edition, args: &[String], toml: Option<&str>) -> bool {
    let off_in_file = toml.is_some_and(|t| {
        t.lines().filter_map(|l| l.split_once('=')).any(|(k, v)| k.trim() == "collect_taken" && v.trim().trim_matches('"').eq_ignore_ascii_case("false"))
    });
    edition.is_fan() && !off_in_file && !args.iter().any(|a| a == "--no-collect-taken")
}

/// Fan edition rule (docs/fan_orders_qol.md, run 82 m): the lawyer takes several Bribe Officials / Employ Police
/// orders in one turn in the Fan edition unless `--no-lawyer-multi` (or `lawyer_multi = false` in
/// `opengoc.toml`); never in the Legacy edition.
pub fn lawyer_multi_on(edition: Edition, args: &[String], toml: Option<&str>) -> bool {
    let off_in_file = toml.is_some_and(|t| {
        t.lines().filter_map(|l| l.split_once('=')).any(|(k, v)| k.trim() == "lawyer_multi" && v.trim().trim_matches('"').eq_ignore_ascii_case("false"))
    });
    edition.is_fan() && !off_in_file && !args.iter().any(|a| a == "--no-lawyer-multi")
}

/// The Collect protection marks of this run ([`collect_taken_on`]); set once by `main`, off in tests.
static COLLECT_TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_collect_taken(on: bool) {
    COLLECT_TAKEN.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn collect_taken() -> bool {
    COLLECT_TAKEN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Run 79 h: the size of the Fan organiser book in the window (F9 in the organiser cycles it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrganiserSize {
    /// The original 800x600 book at 1x, centred, as before run 79 a (no view).
    Original,
    /// 1.25x: the window shows a rectangle of the frame around the book, the book 1.25 times its size.
    X125,
    /// The window shows only the book, scaled to fill it (run 79 a).
    Fill,
}

/// The registry value (DWORD, port subkey) of the Fan organiser size: 1 = Original, 2 = 1.25x, 3 = Fill.
pub const VALUE_ORGANISER_SIZE: &str = "RS_ORGANISER_SIZE";

impl OrganiserSize {
    /// The size when nothing chose one.
    pub const DEFAULT: OrganiserSize = OrganiserSize::X125;

    /// `1` / `original`, `1.25` / `125`, `fill` (an `x` after a number, quotes and a `# comment` are ignored).
    pub fn parse(v: &str) -> Option<Self> {
        match v.split('#').next().unwrap_or("").trim().trim_matches('"').trim().trim_end_matches(['x', 'X']).to_ascii_lowercase().as_str() {
            "1" | "1.0" | "original" | "off" => Some(Self::Original),
            "1.25" | "1,25" | "125" => Some(Self::X125),
            "fill" | "full" => Some(Self::Fill),
            _ => None,
        }
    }

    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Original),
            2 => Some(Self::X125),
            3 => Some(Self::Fill),
            _ => None,
        }
    }

    pub fn code(self) -> u32 {
        match self {
            Self::Original => 1,
            Self::X125 => 2,
            Self::Fill => 3,
        }
    }

    /// The next size of the F9 cycle: Original, 1.25x, Fill, Original ...
    pub fn next(self) -> Self {
        match self {
            Self::Original => Self::X125,
            Self::X125 => Self::Fill,
            Self::Fill => Self::Original,
        }
    }
}

/// Fan edition rule (run 79 h): the organiser size of this run. Legacy: always Original (the file's line, the
/// option and the stored value are ignored). Fan: `--organiser-size 1|1.25|fill` (also `=`, the last one wins), else
/// `organiser_size = ...` in `opengoc.toml` (the last line wins), else the stored value
/// ([`VALUE_ORGANISER_SIZE`]), else [`OrganiserSize::DEFAULT`]. Unknown values are ignored.
pub fn organiser_size(edition: Edition, args: &[String], toml: Option<&str>, stored: Option<u32>) -> OrganiserSize {
    if !edition.is_fan() {
        return OrganiserSize::Original;
    }
    let mut z = None;
    for (k, v) in toml.unwrap_or("").lines().filter_map(|l| l.split_once('=')) {
        if k.trim() == "organiser_size" {
            z = OrganiserSize::parse(v).or(z);
        }
    }
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = match a.as_str() {
            "--organiser-size" => it.next().map(String::as_str),
            s => s.strip_prefix("--organiser-size="),
        };
        if let Some(v) = v {
            z = OrganiserSize::parse(v).or(z);
        }
    }
    z.or_else(|| stored.and_then(OrganiserSize::from_code)).unwrap_or(OrganiserSize::DEFAULT)
}

/// The organiser size in use (set by `main`; the default until then and in tests).
static ORGANISER_SIZE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(2);

pub fn set_organiser_size(z: OrganiserSize) {
    ORGANISER_SIZE.store(z.code(), std::sync::atomic::Ordering::Relaxed);
}

pub fn organiser_size_now() -> OrganiserSize {
    OrganiserSize::from_code(ORGANISER_SIZE.load(std::sync::atomic::Ordering::Relaxed)).unwrap_or(OrganiserSize::DEFAULT)
}

/// The zoom of [`OrganiserSize::X125`].
pub const ORGANISER_ZOOM: f64 = 1.25;

/// Run 79 a / h: the window's view while the organiser is open (Fan only; Legacy always shows the whole frame).
/// `rect` is the organiser's 800x600 area in the `w`x`h` frame (None: no organiser, or its 640 mode).
/// - `Original`: no view.
/// - `Fill` (run 79 a): `rect` when it is smaller than the frame and the frame's pixels outside it are all black,
///   i.e. nothing is drawn beside the organiser (a message box dragged out of the book, a tooltip over its edge, a
///   help window show the whole frame for as long as they stick out). Else None.
/// - `X125`: a rectangle of the frame, the frame's size divided by 1.25 (so the book shows 1.25x its size, 1000x750
///   in a 1904x1000 window), centred on the book and moved into the frame; where the frame is too small for that
///   the largest zoom that still shows the whole book (None when that is 1x). Only content outside this rectangle
///   (not outside the book) falls back to the whole frame.
///
/// Integer / Stretch display modes: see docs/fan_hires.md "The organiser size" (`view_layout`).
pub fn organiser_view(edition: Edition, px: &[u32], w: i32, h: i32, rect: Option<(i32, i32, i32, i32)>, size: OrganiserSize) -> Option<(i32, i32, i32, i32)> {
    if !edition.is_fan() || size == OrganiserSize::Original || px.len() != (w.max(0) as usize) * (h.max(0) as usize) {
        return None;
    }
    let (x, y, rw, rh) = rect?;
    if rw <= 0 || rh <= 0 || x < 0 || y < 0 || x + rw > w || y + rh > h || (rw, rh) == (w, h) {
        return None;
    }
    let (vx, vy, vw, vh) = match size {
        OrganiserSize::X125 => {
            let z = ORGANISER_ZOOM.min(w as f64 / rw as f64).min(h as f64 / rh as f64);
            if z <= 1.0 {
                return None;
            }
            let vw = ((w as f64 / z).round() as i32).clamp(rw, w);
            let vh = ((h as f64 / z).round() as i32).clamp(rh, h);
            let vx = (x + rw / 2 - vw / 2).clamp(0, w - vw);
            let vy = (y + rh / 2 - vh / 2).clamp(0, h - vh);
            (vx, vy, vw, vh)
        }
        _ => (x, y, rw, rh),
    };
    if (vw, vh) == (w, h) {
        return None;
    }
    // an OR over the row (vectorised; run 79 o: `all` stopped at the first lit pixel but scanned a black 2560 x 1440
    // frame a pixel at a time, ~2 ms a frame)
    let black = |row: usize, a: usize, b: usize| px[row * w as usize + a..row * w as usize + b].iter().fold(0, |m, &p| m | p) & 0xFF_FFFF == 0;
    let (x0, x1) = (vx as usize, (vx + vw) as usize);
    for row in 0..h as usize {
        let inside = (vy as usize..(vy + vh) as usize).contains(&row);
        let ok = if inside { black(row, 0, x0) && black(row, x1, w as usize) } else { black(row, 0, w as usize) };
        if !ok {
            return None;
        }
    }
    Some((vx, vy, vw, vh))
}

/// Run 79 e: the registry value (DWORD, port subkey) of the Fan street zoom. Run 81 a: the zoom in percent (100,
/// 125, 150, 175, 200, 250, 300; the mouse wheel and F9 write it); the run 79 e values 1 = off and 2 = 2x still
/// read. Missing: automatic ([`street_zoom_auto`]).
pub const VALUE_STREET_ZOOM: &str = "RS_STREET_ZOOM";

/// Run 81 a: the registry value (DWORD, percent) of the zoom F9 goes back to from 1x (the last zoom used above 1x;
/// missing: 2x).
pub const VALUE_STREET_ZOOM_F9: &str = "RS_STREET_ZOOM_F9";

/// Run 81 a: the Fan street zoom levels in quarters (1x, 1.25x, 1.5x, 1.75x, 2x, 2.5x, 3x).
pub const STREET_ZOOM_STEPS: [i32; 7] = [4, 5, 6, 7, 8, 10, 12];

/// The Fan street zoom when nothing chose one (docs/fan_pixel_filter.md step 2), in quarters: 2x when the game is
/// drawn at UI scale 1 on a frame of at least 1600 x 900 (the 2x view is then still about the original 800 x 600
/// street view's size: 1904 x 1000 gives 948 x 475), else 1x (a smaller screen would show too little of the city;
/// at UI scale 2 and up the display already enlarges the whole picture). A headless run (`--png` ...) is always 1x
/// unless asked.
pub fn street_zoom_auto(w: i32, h: i32, ui_k: i32, headless: bool) -> i32 {
    if !headless && ui_k == 1 && w >= 1600 && h >= 900 {
        8
    } else {
        4
    }
}

/// A street zoom written as `1`, `1.25`, `1.5x`, `250%`, `on` (2x), `off` (1x), or a stored percent (`150`; run
/// 79 e's stored 1 / 2 are 1x / 2x): the zoom in quarters, `None` when it is not one of [`STREET_ZOOM_STEPS`].
pub fn street_zoom_value(v: &str) -> Option<i32> {
    let v = v.split('#').next().unwrap_or("").trim().trim_matches('"').trim();
    let pct = match v.to_ascii_lowercase().as_str() {
        "on" => 200.0,
        "off" => 100.0,
        v => match v.strip_suffix('%') {
            Some(p) => p.trim().parse::<f64>().ok()?,
            None => {
                let x = v.trim_end_matches('x').trim().parse::<f64>().ok()?;
                if x >= 25.0 {
                    x
                } else {
                    x * 100.0
                }
            }
        },
    };
    let q = pct / 25.0;
    (q.fract() == 0.0 && STREET_ZOOM_STEPS.contains(&(q as i32))).then_some(q as i32)
}

/// Fan edition rule (docs/fan_pixel_filter.md steps 2 and 3): the street zoom this run starts with, in quarters.
/// Legacy: always 4 = 1x (the file's line, the option and the stored value are ignored). Fan: `--street-zoom Z`
/// (also `=`, the last one wins; Z as [`street_zoom_value`]: 1, 1.25, 1.5, 1.75, 2, 2.5, 3, on, off), else
/// `street_zoom = Z` in `opengoc.toml` (the last line wins), else the stored value ([`VALUE_STREET_ZOOM`], the
/// last zoom the wheel / F9 left), else `None` = automatic ([`street_zoom_auto`]). Unknown values are ignored. The
/// wheel changes it while playing. Drawing only: the simulation never sees it.
pub fn street_zoom(edition: Edition, args: &[String], toml: Option<&str>, stored: Option<u32>) -> Option<i32> {
    if !edition.is_fan() {
        return Some(4);
    }
    let mut z = None;
    for (k, v) in toml.unwrap_or("").lines().filter_map(|l| l.split_once('=')) {
        if k.trim() == "street_zoom" {
            z = street_zoom_value(v).or(z);
        }
    }
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = match a.as_str() {
            "--street-zoom" => it.next().map(String::as_str),
            s => s.strip_prefix("--street-zoom="),
        };
        if let Some(v) = v {
            z = street_zoom_value(v).or(z);
        }
    }
    z.or_else(|| stored.and_then(|v| street_zoom_value(&v.to_string())))
}

/// The street zoom in use, in quarters (set by `main`; 4 = 1x until then and in tests).
static STREET_ZOOM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(4);

/// Run 81 a: the zoom F9 goes back to from 1x, in quarters.
static STREET_ZOOM_F9: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(8);

#[allow(dead_code)]
pub fn set_street_zoom(q: i32) {
    let q = q.clamp(1, 12);
    STREET_ZOOM.store(q, std::sync::atomic::Ordering::Relaxed);
    if q > 4 {
        STREET_ZOOM_F9.store(q, std::sync::atomic::Ordering::Relaxed);
    }
}

#[allow(dead_code)]
pub fn street_zoom_now() -> i32 {
    STREET_ZOOM.load(std::sync::atomic::Ordering::Relaxed)
}

/// Run 81 a: the zoom F9 brings back from 1x (the last zoom above 1x, quarters).
#[allow(dead_code)]
pub fn street_zoom_f9() -> i32 {
    STREET_ZOOM_F9.load(std::sync::atomic::Ordering::Relaxed)
}

/// Run 81 a: sets the zoom F9 brings back (a stored [`VALUE_STREET_ZOOM_F9`]; values above 1x only).
#[allow(dead_code)]
pub fn set_street_zoom_f9(q: i32) {
    if q > 4 {
        STREET_ZOOM_F9.store(q.min(12), std::sync::atomic::Ordering::Relaxed);
    }
}

/// Run 81 a: a zoom in quarters as the player reads it ("1.25x", "2x").
pub fn street_zoom_name(q: i32) -> String {
    let s = format!("{:.2}", f64::from(q) / 4.0);
    format!("{}x", s.trim_end_matches('0').trim_end_matches('.'))
}

/// Fan edition rule (docs/fan_pixel_filter.md): the display settings for `edition`. The Fan edition offers the
/// pixel-art display filter (on unless turned off: Shift+F11, `--display-filter sharp|smooth`, `--sharp` /
/// `--smooth`, `display_filter = "..."` in `opengoc.toml`); the Legacy edition never uses it and ignores the
/// file's line, so it shows its frames exactly as before. Display only: nothing in the game changes.
pub fn display_settings(edition: Edition, stored: platform::display::Settings, args: &[String], toml: Option<&str>) -> platform::display::Settings {
    let fan = edition.is_fan();
    let s = if fan { stored.with_toml(toml).with_args(args) } else { stored };
    platform::display::Settings { pixel_art_offered: fan, ..s }
}

#[cfg(all(test, not(feature = "fan-edition")))]
#[test]
fn fan_requests_are_refused_and_preferences_fall_back() {
    for args in [vec!["--edition", "fan"], vec!["--edition=Fan"], vec!["--fan"]] {
        let args = args.into_iter().map(String::from).collect::<Vec<_>>();
        assert_eq!(Edition::from_args(&args), Err("This build has no Fan edition."));
    }
    assert_eq!(Edition::saved(Some("edition = \"fan\"")), Edition::Legacy);
    assert!(!Edition::default().is_fan());
}

#[cfg(all(test, feature = "fan-edition"))]
mod tests {
    use super::*;

    #[test]
    fn fan_is_opt_in() {
        assert_eq!(Edition::from_args(&["--edition".into(), "fan".into()]), Ok(Some(Edition::Fan)));
        assert_eq!(Edition::saved(Some("edition = \"fan\"")), Edition::Fan);
        assert_eq!(Edition::saved(None), Edition::Legacy);
    }

    /// Run 82 m (docs/fan_orders_qol.md): the Collect protection marks and the lawyer's several orders: Fan on
    /// unless switched off by flag or `opengoc.toml`; Legacy never.
    #[test]
    fn orders_qol_switches() {
        for (f, flag, key) in [
            (collect_taken_on as fn(Edition, &[String], Option<&str>) -> bool, "--no-collect-taken", "collect_taken = false"),
            (lawyer_multi_on, "--no-lawyer-multi", "lawyer_multi = false"),
        ] {
            assert!(f(Edition::Fan, &[], None));
            assert!(!f(Edition::Legacy, &[], None));
            assert!(!f(Edition::Fan, &[flag.into()], None));
            assert!(!f(Edition::Fan, &[], Some(key)));
            assert!(f(Edition::Fan, &[], Some("unrelated = false")));
        }
    }

    #[test]
    fn street_zoom_only_in_fan() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let t = Some("street_zoom = 2 # big");
        assert_eq!(street_zoom(Edition::Legacy, &a(&["--street-zoom", "2"]), t, Some(2)), Some(4));
        assert_eq!(street_zoom(Edition::Fan, &[], None, None), None);
        assert_eq!(street_zoom(Edition::Fan, &[], None, Some(2)), Some(8), "run 79 e's stored 2");
        assert_eq!(street_zoom(Edition::Fan, &[], None, Some(1)), Some(4), "run 79 e's stored 1");
        assert_eq!(street_zoom(Edition::Fan, &[], None, Some(175)), Some(7), "run 81 a: percent");
        assert_eq!(street_zoom(Edition::Fan, &[], Some("street_zoom = \"1\""), Some(2)), Some(4));
        assert_eq!(street_zoom(Edition::Fan, &[], t, Some(1)), Some(8));
        assert_eq!(street_zoom(Edition::Fan, &a(&["--street-zoom=1"]), t, Some(2)), Some(4));
        assert_eq!(street_zoom(Edition::Fan, &a(&["--street-zoom", "2x"]), None, None), Some(8));
        assert_eq!(street_zoom(Edition::Fan, &a(&["--street-zoom", "7"]), None, Some(2)), Some(8), "unknown: ignored");
        // run 81 a: the wheel's levels by name
        for (v, q) in [("1.25", 5), ("1.5x", 6), ("1.75", 7), ("2.5", 10), ("3", 12), ("3X", 12), ("250%", 10), ("on", 8), ("off", 4), ("125", 5)] {
            assert_eq!(street_zoom(Edition::Fan, &a(&["--street-zoom", v]), None, None), Some(q), "{v}");
        }
        for v in ["1.3", "4", "0", "", "x", "2.25"] {
            assert_eq!(street_zoom_value(v), None, "{v}");
        }
        assert_eq!(street_zoom(Edition::Fan, &[], Some("street_zoom = 1.5"), None), Some(6));
        assert_eq!(STREET_ZOOM_STEPS.map(street_zoom_name), ["1x", "1.25x", "1.5x", "1.75x", "2x", "2.5x", "3x"]);
        // automatic: the owner's 1904 x 1000 window at UI scale 1 -> 2x; small screens, UI scale 2, headless -> 1x
        assert_eq!(street_zoom_auto(1904, 1000, 1, false), 8);
        assert_eq!(street_zoom_auto(1920, 1080, 1, false), 8);
        assert_eq!(street_zoom_auto(1280, 720, 1, false), 4);
        assert_eq!(street_zoom_auto(1280, 720, 2, false), 4);
        assert_eq!(street_zoom_auto(1920, 1080, 2, false), 4);
        assert_eq!(street_zoom_auto(1904, 1000, 1, true), 4);
    }

    use super::*;

    #[test]
    fn pixel_art_filter_only_in_fan() {
        use platform::display::{Sampling, Settings};
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let toml = Some("display_filter = \"pixel-art\"
");
        for stored in [Settings::default(), Settings { pixel_art: Some(true), ..Settings::default() }, Settings { smooth: true, ..Settings::default() }] {
            for a in [&[][..], &["--display-filter", "pixel-art"]] {
                let l = display_settings(Edition::Legacy, stored, &args(a), toml);
                assert!(!l.pixel_art_offered);
                assert_ne!(l.sampling(), Sampling::PixelArt);
                assert_eq!(l.sampling(), if stored.smooth { Sampling::Smooth } else { Sampling::Sharp });
                assert!(l.values().iter().all(|(n, _)| *n != platform::display::VALUE_FILTER));
            }
        }
        // Fan: on by default, the file and the command line can turn it off (the command line wins).
        let d = Settings::default();
        assert_eq!(display_settings(Edition::Fan, d, &[], None).sampling(), Sampling::PixelArt);
        assert_eq!(display_settings(Edition::Fan, d, &[], Some("display_filter = smooth")).sampling(), Sampling::Smooth);
        assert_eq!(display_settings(Edition::Fan, d, &args(&["--display-filter", "pixel-art"]), Some("display_filter = sharp")).sampling(), Sampling::PixelArt);
        assert_eq!(display_settings(Edition::Fan, Settings { pixel_art: Some(false), smooth: false, ..d }, &[], None).sampling(), Sampling::Sharp);
    }

    #[test]
    fn ui_scale() {
        let auto = UiScale::Auto;
        assert_eq!(auto.logical((800, 600)), ((800, 600), 1));
        assert_eq!(auto.logical((1920, 1080)), ((1920, 1080), 1));
        assert_eq!(auto.logical((2560, 1440)), ((1280, 720), 2));
        assert_eq!(auto.logical((3440, 1440)), ((1720, 720), 2));
        assert_eq!(auto.logical((2560, 1080)), ((2560, 1080), 1));
        assert_eq!(auto.logical((3840, 2160)), ((1280, 720), 3));
        assert_eq!(auto.logical((7680, 4320)), ((1280, 720), 6));
        assert_eq!(UiScale::X(1).logical((3840, 2160)), ((3840, 2160), 1));
        assert_eq!(UiScale::X(2).logical((1920, 1080)), ((1920, 1080), 1));
        assert_eq!(UiScale::X(2).logical((2560, 1440)), ((1280, 720), 2));
        assert_eq!(UiScale::X(2).logical((3840, 2160)), ((1920, 1080), 2));
        assert_eq!(UiScale::X(3).logical((3840, 2160)), ((1280, 720), 3));
        assert_eq!(UiScale::X(4).logical((3840, 2160)), ((1280, 720), 3));
        assert_eq!(UiScale::X(3).logical((800, 600)), ((800, 600), 1));
        // every logical frame is a valid Fan screen
        for s in UI_STEPS {
            for (_, r) in &FAN_SIZES[1..] {
                let (w, h) = Edition::Fan.screen(Some(r)).0;
                let ((lw, lh), k) = s.logical((w, h));
                assert!(lw * k <= w && lh * k <= h, "{s:?} {r}");
                assert!(k == 1 || (lw >= UI_BASE.0 && lh >= UI_BASE.1), "{s:?} {r}");
            }
        }
        // options, stored values, button steps
        assert_eq!(UiScale::parse(&a(&["game", "--ui-scale", "2"]), None), Some(UiScale::X(2)));
        assert_eq!(UiScale::parse(&a(&["game"]), Some("ui_scale = \"auto\"")), Some(UiScale::Auto));
        assert_eq!(UiScale::parse(&a(&["game", "--ui-scale", "1x"]), Some("ui_scale = 2")), Some(UiScale::X(1)));
        assert_eq!(UiScale::parse(&a(&["game", "--ui-scale", "9"]), None), None);
        for s in UI_STEPS {
            assert_eq!(UiScale::from_code(Some(s.code())), s);
        }
        assert_eq!(UiScale::from_code(None), UiScale::Auto);
        assert_eq!(UiScale::Auto.next().label(), "UI Scale 1x");
        assert_eq!(UiScale::X(3).next(), UiScale::Auto);
    }

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// The Legacy sizes are exactly the old `--res` table, in both editions; other sizes only in the Fan one.
    #[test]
    fn screen_sizes() {
        for e in [Edition::Legacy, Edition::Fan] {
            assert_eq!(e.screen(None), ((800, 600), None));
            assert_eq!(e.screen(Some("640")), ((640, 480), None));
            assert_eq!(e.screen(Some("800")), ((800, 600), None));
            assert_eq!(e.screen(Some("1024")), ((1024, 768), None));
        }
        // the old table: anything but the three exact values is 800 x 600 in the Legacy edition
        assert_eq!(Edition::Legacy.screen(Some("640x480")).0, (800, 600));
        assert_eq!(Edition::Legacy.screen(Some(" 640")).0, (800, 600));
        assert_eq!(Edition::Fan.screen(Some("640x480")), ((640, 480), None));
        assert_eq!(Edition::Fan.screen(Some("1024x768")), ((1024, 768), None));
        let (s, err) = Edition::Legacy.screen(Some("1920x1080"));
        assert_eq!(s, (800, 600));
        assert!(err.is_some());
        assert_eq!(Edition::Fan.screen(Some("1920x1080")), ((1920, 1080), None));
        assert_eq!(Edition::Fan.screen(Some("2560X1440")), ((2560, 1440), None));
        assert_eq!(Edition::Fan.screen(Some("100x100")).0, (640, 480));
        assert_eq!(Edition::Fan.screen(Some("99999x99999")).0, MAX);
        assert_eq!(Edition::Fan.screen(Some("big")).0, (800, 600));
    }

    #[test]
    fn fan_screen_choice() {
        // first run: Desktop; the stored value round-trips, also with the original three in use
        assert_eq!(FanScreen::from_code(None), FanScreen::DEFAULT);
        assert_eq!(FanScreen::DEFAULT.res(), "desktop");
        for pick in 0..FAN_SIZES.len() {
            for on in [true, false] {
                let f = FanScreen { on, pick };
                assert_eq!(FanScreen::from_code(Some(f.code())), f, "{f:?}");
            }
        }
        assert_eq!(FanScreen { on: true, pick: 7 }.code(), 1920 << 16 | 1080);
        assert_eq!(FanScreen::from_code(Some(1234 << 16 | 567)), FanScreen::DEFAULT);
        // clicks: the first chooses the shown size, the next ones step through the list and wrap
        let mut f = FanScreen { on: false, pick: 3 };
        f.click();
        assert_eq!(f, FanScreen { on: true, pick: 3 });
        f.click();
        assert_eq!(f.label(), "1440x900");
        let mut f = FanScreen { on: true, pick: FAN_SIZES.len() - 1 };
        f.click();
        assert_eq!(f.label(), "Desktop");
        // every listed size is a valid Fan --res
        for (_, r) in &FAN_SIZES[1..] {
            let (s, err) = Edition::Fan.screen(Some(r));
            assert!(err.is_none());
            assert_eq!(format!("{}x{}", s.0, s.1), *r);
        }
    }

    #[test]
    fn desktop_size() {
        assert_eq!(desktop_frame(1920, 1080, 96), (1920, 1080));
        assert_eq!(desktop_frame(2560, 1440, 120), (2560, 1440));
        assert_eq!(desktop_frame(3840, 2160, 144), (1920, 1080));
        assert_eq!(desktop_frame(3840, 2160, 192), (1920, 1080));
        assert_eq!(desktop_frame(2880, 1800, 192), (1440, 900));
        assert_eq!(desktop_frame(1024, 600, 96), (1024, 600));
        assert_eq!(desktop_frame(800, 600, 192), (640, 480));
        let d = || Some((3840, 2160, 96));
        assert_eq!(resolve_desktop(Edition::Fan, Some("Desktop".into()), d), Some("3840x2160".into()));
        assert_eq!(resolve_desktop(Edition::Fan, Some("desktop".into()), || None), Some("1920x1080".into()));
        assert_eq!(resolve_desktop(Edition::Legacy, Some("desktop".into()), d), Some("desktop".into()));
        assert_eq!(resolve_desktop(Edition::Fan, Some("800".into()), d), Some("800".into()));
        assert_eq!(resolve_desktop(Edition::Fan, None, d), None);
    }

    #[test]
    fn organiser_view_rules() {
        let (w, h) = (1920, 1080);
        let rect = Some((560, 240, 800, 600));
        let mut px = vec![0u32; (w * h) as usize];
        // inside the rect: anything goes
        px[(300 * w + 600) as usize] = 0xFF_FFFF;
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, rect, OrganiserSize::Fill), rect);
        // Legacy: never
        assert_eq!(organiser_view(Edition::Legacy, &px, w, h, rect, OrganiserSize::Fill), None);
        // something drawn beside the organiser: the whole frame
        px[(100 * w + 5) as usize] = 1;
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, rect, OrganiserSize::Fill), None);
        px[(100 * w + 5) as usize] = 0;
        px[(500 * w + 1400) as usize] = 1;
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, rect, OrganiserSize::Fill), None);
        px[(500 * w + 1400) as usize] = 0;
        // no organiser rect, the frame itself, a rect outside the frame
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, None, OrganiserSize::Fill), None);
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, Some((0, 0, w, h)), OrganiserSize::Fill), None);
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, Some((1200, 0, 800, 600)), OrganiserSize::Fill), None);
        let small = vec![0u32; 800 * 600];
        assert_eq!(organiser_view(Edition::Fan, &small, 800, 600, Some((0, 0, 800, 600)), OrganiserSize::Fill), None);
    }

    /// Run 79 h: the owner's window, 1904x1000 at 1x; the book 800x600 at the middle.
    #[test]
    fn organiser_view_125() {
        let (w, h) = (1904, 1000);
        let rect = Some((552, 200, 800, 600));
        let mut px = vec![0u32; (w * h) as usize];
        px[(300 * w + 600) as usize] = 0xFF_FFFF;
        let v = organiser_view(Edition::Fan, &px, w, h, rect, OrganiserSize::X125).unwrap();
        assert_eq!(v, (191, 100, 1523, 800));
        // the book is inside it and centred (to a pixel)
        assert!(v.0 <= 552 && v.0 + v.2 >= 1352 && v.1 <= 200 && v.1 + v.3 >= 800);
        assert!((v.0 + v.2 / 2 - 952).abs() <= 1 && (v.1 + v.3 / 2 - 500).abs() <= 1);
        // the presenter: Fit gives 1903x1000 (the book about 1.25x: 999.6 x 749.7), the corners map exactly
        let l = platform::display::view_layout(w, h, v.2, v.3, platform::display::ScaleMode::Fit);
        assert_eq!((l.w, l.h), (1903, 1000));
        let book_w = 800.0 * l.w as f64 / v.2 as f64;
        assert!((book_w - 1000.0).abs() < 1.0);
        assert_eq!(platform::display::view_to_frame(l, v.2, v.3, v.0, v.1, l.x, l.y), (v.0, v.1));
        let (ex, ey) = platform::display::view_to_frame(l, v.2, v.3, v.0, v.1, w - 1, h - 1);
        assert!((v.0 + v.2 - 2..=v.0 + v.2).contains(&ex) && (v.1 + v.3 - 2..=v.1 + v.3).contains(&ey), "{ex} {ey}");
        // the book's own corners on the screen map to the book's corners
        let sx = |fx: i32| l.x + ((fx - v.0) as i64 * l.w as i64 / v.2 as i64) as i32;
        let sy = |fy: i32| l.y + ((fy - v.1) as i64 * l.h as i64 / v.3 as i64) as i32;
        let (bx, by) = platform::display::view_to_frame(l, v.2, v.3, v.0, v.1, sx(552), sy(200));
        assert!((551..=552).contains(&bx) && (199..=200).contains(&by), "{bx} {by}");
        let (bx, by) = platform::display::view_to_frame(l, v.2, v.3, v.0, v.1, sx(1352), sy(800));
        assert!((1351..=1352).contains(&bx) && (799..=800).contains(&by), "{bx} {by}");
        // content beside the book but inside the view: still the view; outside the view: the whole frame
        px[(150 * w + 300) as usize] = 1;
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, rect, OrganiserSize::X125), Some(v));
        px[(150 * w + 300) as usize] = 0;
        px[(150 * w + 100) as usize] = 1;
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, rect, OrganiserSize::X125), None);
        px[(150 * w + 100) as usize] = 0;
        // Original: none; Legacy: never
        assert_eq!(organiser_view(Edition::Fan, &px, w, h, rect, OrganiserSize::Original), None);
        assert_eq!(organiser_view(Edition::Legacy, &px, w, h, rect, OrganiserSize::X125), None);
        assert_eq!(organiser_view(Edition::Legacy, &px, w, h, rect, OrganiserSize::Fill), None);
        // a frame too small for 1.25x: the largest zoom that shows the book (1000x700: 1.1667x)
        let (w, h) = (1000, 700);
        let px = vec![0u32; (w * h) as usize];
        let v = organiser_view(Edition::Fan, &px, w, h, Some((100, 50, 800, 600)), OrganiserSize::X125).unwrap();
        assert_eq!(v, (72, 50, 857, 600));
        // 800x600 and 1024x768 (z = 1.25: 819x614)
        let px = vec![0u32; 800 * 600];
        assert_eq!(organiser_view(Edition::Fan, &px, 800, 600, Some((0, 0, 800, 600)), OrganiserSize::X125), None);
        let px = vec![0u32; 1024 * 768];
        assert_eq!(organiser_view(Edition::Fan, &px, 1024, 768, Some((112, 84, 800, 600)), OrganiserSize::X125), Some((103, 77, 819, 614)));
        // the book at the frame's edge: the view is moved into the frame
        let px = vec![0u32; 1904 * 1000];
        let v = organiser_view(Edition::Fan, &px, 1904, 1000, Some((0, 0, 800, 600)), OrganiserSize::X125).unwrap();
        assert_eq!((v.0, v.1), (0, 0));
    }

    #[test]
    fn organiser_size_cycle_and_storage() {
        use OrganiserSize::*;
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(Original.next(), X125);
        assert_eq!(X125.next(), Fill);
        assert_eq!(Fill.next(), Original);
        for z in [Original, X125, Fill] {
            assert_eq!(OrganiserSize::from_code(z.code()), Some(z));
        }
        assert_eq!(OrganiserSize::from_code(0), None);
        assert_eq!(OrganiserSize::from_code(9), None);
        // default 1.25x
        assert_eq!(organiser_size(Edition::Fan, &[], None, None), X125);
        // stored, then toml, then the command line
        assert_eq!(organiser_size(Edition::Fan, &[], None, Some(3)), Fill);
        assert_eq!(organiser_size(Edition::Fan, &[], Some("organiser_size = \"1\" # x"), Some(3)), Original);
        assert_eq!(organiser_size(Edition::Fan, &[], Some("organiser_size = 1\norganiser_size = fill"), None), Fill);
        assert_eq!(organiser_size(Edition::Fan, &a(&["--organiser-size", "1.25"]), Some("organiser_size = fill"), Some(1)), X125);
        assert_eq!(organiser_size(Edition::Fan, &a(&["--organiser-size=1x"]), None, Some(3)), Original);
        assert_eq!(organiser_size(Edition::Fan, &a(&["--organiser-size", "FILL", "--organiser-size", "1.25x"]), None, None), X125);
        // unknown values are ignored
        assert_eq!(organiser_size(Edition::Fan, &a(&["--organiser-size", "7"]), Some("organiser_size = big"), Some(3)), Fill);
        assert_eq!(organiser_size(Edition::Fan, &[], None, Some(9)), X125);
        // Legacy: never
        assert_eq!(organiser_size(Edition::Legacy, &a(&["--organiser-size", "fill"]), Some("organiser_size = fill"), Some(3)), Original);
        assert_eq!(OrganiserSize::parse("125"), Some(X125));
    }
}
