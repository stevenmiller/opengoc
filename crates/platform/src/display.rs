// SPDX-License-Identifier: GPL-3.0-or-later
//! Presentation of a frame (any size: 640×480, 800×600, 1024×768, or a tool's canvas) in a window or on a
//! monitor (pure, platform-independent). Display only: the frame itself is never changed.
//!
//! Scale modes ([`ScaleMode`], docs/systems/frontend.md "Display scaling"):
//! - `Integer`: the largest whole multiple of the frame size that fits, centred, black bars around it (sharp,
//!   evenly sized pixels). A client area smaller than the frame falls back to `Fit` (scaled down) so no part
//!   of the frame is cut off.
//! - `Fit` (the default): the largest rectangle of the frame's aspect ratio that fits, centred, letterboxed /
//!   pillarboxed.
//! - `Stretch`: the whole client area, aspect ratio ignored.
//!
//! Sampling: **smooth by default** (owner's call 2026-11-24, [`Settings::default`]); the sharp mode shows, for
//! every destination pixel `j`, source pixel `j * src / dst` (rounded down), the same formula [`to_frame`] uses for
//! the mouse, so the pixel under the pointer is exactly the frame pixel a click goes to. The `smooth` default is
//! area-weighted per axis ("sharp
//! bilinear"): at whole factors it is the same as nearest, at fractional ones only the destination pixels
//! straddling a source-pixel edge blend the two neighbours; a source pixel whose edges do not fall inside a
//! destination pixel keeps a hard step beside a blended one. `linear` ([`Sampling::Linear`], `--display-filter
//! linear`) is bilinear interpolation at the destination pixel's centre: every destination pixel mixing two source
//! pixels takes the same two taps, so an edge is spread over the same width everywhere (measured in
//! `tests::scaling_uniformity_numbers`; docs/ui-parity.md "Smooth scaling"). The Fan edition's `pixel-art` filter
//! ([`Sampling::PixelArt`], [`crate::pixel_filter`], docs/fan_pixel_filter.md) first enlarges the frame by a whole
//! factor with an edge-aware pixel-art upscaler, then scales that smoothly to the shown size. All of them change
//! only the picture: the layout, and so the mouse mapping, is the same.

/// How the frame is scaled into the client area (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ScaleMode {
    Integer,
    #[default]
    Fit,
    Stretch,
}

impl ScaleMode {
    pub const ALL: [ScaleMode; 3] = [ScaleMode::Integer, ScaleMode::Fit, ScaleMode::Stretch];

    /// The command-line / settings name.
    pub fn name(self) -> &'static str {
        match self {
            ScaleMode::Integer => "integer",
            ScaleMode::Fit => "fit",
            ScaleMode::Stretch => "stretch",
        }
    }

    /// From a command-line name (`integer` / `pixel`, `fit` / `aspect`, `stretch` / `fill`; any case).
    pub fn parse(s: &str) -> Option<ScaleMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "integer" | "int" | "pixel" | "pixels" | "whole" => Some(ScaleMode::Integer),
            "fit" | "aspect" | "4:3" => Some(ScaleMode::Fit),
            "stretch" | "fill" => Some(ScaleMode::Stretch),
            _ => None,
        }
    }

    /// The next mode of the cycle Integer → Fit → Stretch → Integer (the Ctrl+F11 key).
    pub fn next(self) -> ScaleMode {
        match self {
            ScaleMode::Integer => ScaleMode::Fit,
            ScaleMode::Fit => ScaleMode::Stretch,
            ScaleMode::Stretch => ScaleMode::Integer,
        }
    }

    /// The stored number (0 integer, 1 fit, 2 stretch).
    pub fn code(self) -> u32 {
        match self {
            ScaleMode::Integer => 0,
            ScaleMode::Fit => 1,
            ScaleMode::Stretch => 2,
        }
    }

    pub fn from_code(c: u32) -> Option<ScaleMode> {
        ScaleMode::ALL.into_iter().find(|m| m.code() == c)
    }
}

/// How the frame's pixels are turned into the shown ones (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sampling {
    /// Nearest neighbour.
    #[default]
    Sharp,
    /// Area-weighted ("sharp bilinear"): only the destination pixels that straddle a source-pixel edge blend.
    Smooth,
    /// Bilinear interpolation at the destination pixel's centre: every destination pixel takes its two nearest
    /// source pixels per axis, so an edge keeps one width along the whole picture.
    Linear,
    /// The pixel-art upscaler, then smooth (Fan edition only, [`Settings::pixel_art_offered`]).
    PixelArt,
}

impl Sampling {
    /// The command-line / settings name.
    pub fn name(self) -> &'static str {
        match self {
            Sampling::Sharp => "sharp",
            Sampling::Smooth => "smooth",
            Sampling::Linear => "linear",
            Sampling::PixelArt => "pixel-art",
        }
    }

    /// From a `--display-filter` / `display_filter` name (any case): `sharp` / `none` / `off` / `nearest`,
    /// `smooth` / `bilinear` (the area-weighted filter the port has always had),
    /// `linear` / `interpolate` (bilinear at the pixel centre), `pixel-art` / `pixelart` / `pixel` / `xbr` / `on`.
    pub fn parse(s: &str) -> Option<Sampling> {
        match s.trim().trim_matches('"').trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "sharp" | "none" | "off" | "nearest" => Some(Sampling::Sharp),
            "smooth" | "bilinear" => Some(Sampling::Smooth),
            "linear" | "interpolate" | "interpolation" => Some(Sampling::Linear),
            "pixel-art" | "pixelart" | "pixel" | "xbr" | "on" => Some(Sampling::PixelArt),
            _ => None,
        }
    }
}

/// The stored wide view (the launcher's View size and the game's Screen size, GU48): width << 16 | height, 0 for the
/// game's own frames. Missing: never chosen.
pub const VALUE_VIEW_SIZE: &str = "RS_VIEW_SIZE";

/// [`VALUE_VIEW_SIZE`] for a wide view, or for none.
pub fn view_size_code(view: Option<(i32, i32)>) -> u32 {
    view.map_or(0, |(w, h)| (w as u32 & 0xFFFF) << 16 | (h as u32 & 0xFFFF))
}

/// The wide view of a stored [`VALUE_VIEW_SIZE`]; none for 0 and for a size no launcher or game writes.
pub fn view_size_from_code(v: u32) -> Option<(i32, i32)> {
    let (w, h) = ((v >> 16) as i32, (v & 0xFFFF) as i32);
    ((640..=7680).contains(&w) && (480..=4320).contains(&h) && (w > 1024 || h > 768)).then_some((w, h))
}

/// The display settings: scale mode, sampling and fullscreen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub mode: ScaleMode,
    /// Area-weighted sampling instead of nearest neighbour (see the module docs).
    pub smooth: bool,
    /// Bilinear interpolation at the pixel centre ([`Sampling::Linear`]; only with `smooth` on, which it implies).
    pub linear: bool,
    /// Borderless fullscreen on the window's monitor.
    pub fullscreen: bool,
    /// The pixel-art filter chosen on (`Some(true)`) or off (`Some(false)`, then `smooth` picks sharp / smooth);
    /// `None`: never chosen, on by default where it is offered.
    pub pixel_art: Option<bool>,
    /// Whether the pixel-art filter is offered (the Fan edition; set by the program, not stored). Off (Legacy):
    /// the filter is never used and Shift+F11 only toggles sharp / smooth, as before.
    pub pixel_art_offered: bool,
}

impl Default for Settings {
    /// Smooth by default (owner's call 2026-11-24): with plain pixel copying a window that is not a whole multiple of the
    /// frame shows uneven, grainy pixels; smooth blends only the source pixels that straddle a destination pixel and is
    /// identical to sharp at whole factors. Sharp stays one key press (Shift+F11) or `--sharp` away.
    fn default() -> Settings {
        Settings { mode: ScaleMode::default(), smooth: true, linear: false, fullscreen: true, pixel_art: None, pixel_art_offered: false }
    }
}

/// The stored value names (DWORDs).
pub const VALUE_MODE: &str = "RS_DISPLAY_MODE";
pub const VALUE_SMOOTH: &str = "RS_DISPLAY_SMOOTH";
/// The bilinear filter (1 on, 0 off; only read with `VALUE_SMOOTH` on).
pub const VALUE_LINEAR: &str = "RS_DISPLAY_LINEAR";
/// The stored fullscreen choice. "V2": the default became fullscreen (owner, 2026-11-25); the old value "RS_FULLSCREEN" was
/// written by every earlier run whatever the player chose, so it is ignored and the new default applies once.
pub const VALUE_FULLSCREEN: &str = "RS_FULLSCREEN_V2";
/// The pixel-art filter (1 on, 0 off; stored only by the Fan edition).
pub const VALUE_FILTER: &str = "RS_DISPLAY_FILTER";

impl Settings {
    /// From stored values (`get(name)`); a missing or unknown value keeps its default.
    pub fn from_stored(get: impl Fn(&str) -> Option<u32>) -> Settings {
        let d = Settings::default();
        Settings {
            mode: get(VALUE_MODE).and_then(ScaleMode::from_code).unwrap_or(d.mode),
            smooth: get(VALUE_SMOOTH).map_or(d.smooth, |v| v != 0),
            linear: get(VALUE_LINEAR).map_or(d.linear, |v| v != 0),
            fullscreen: get(VALUE_FULLSCREEN).map_or(d.fullscreen, |v| v != 0),
            pixel_art: get(VALUE_FILTER).map(|v| v != 0),
            pixel_art_offered: false,
        }
    }

    /// The values to store (name, DWORD); the filter only where it is offered and chosen.
    pub fn values(&self) -> Vec<(&'static str, u32)> {
        let mut v = vec![
            (VALUE_MODE, self.mode.code()),
            (VALUE_SMOOTH, u32::from(self.smooth)),
            (VALUE_LINEAR, u32::from(self.smooth && self.linear)),
            (VALUE_FULLSCREEN, u32::from(self.fullscreen)),
        ];
        if let (true, Some(on)) = (self.pixel_art_offered, self.pixel_art) {
            v.push((VALUE_FILTER, u32::from(on)));
        }
        v
    }

    /// The sampling in use: pixel-art where offered and not turned off, else sharp / smooth / linear.
    pub fn sampling(&self) -> Sampling {
        if self.pixel_art_offered && self.pixel_art.unwrap_or(true) {
            Sampling::PixelArt
        } else if !self.smooth {
            Sampling::Sharp
        } else if self.linear {
            Sampling::Linear
        } else {
            Sampling::Smooth
        }
    }

    /// Choose `s` (pixel-art only takes effect where offered).
    pub fn set_sampling(&mut self, s: Sampling) {
        self.pixel_art = Some(s == Sampling::PixelArt);
        if s != Sampling::PixelArt {
            self.smooth = matches!(s, Sampling::Smooth | Sampling::Linear);
            self.linear = s == Sampling::Linear;
        }
    }

    /// The Shift+F11 key: sharp -> smooth -> linear -> pixel-art -> sharp where the filter is offered, else
    /// sharp -> smooth -> linear -> sharp.
    pub fn next_sampling(&mut self) {
        let next = match (self.sampling(), self.pixel_art_offered) {
            (Sampling::Sharp, _) => Sampling::Smooth,
            (Sampling::Smooth, true) => Sampling::PixelArt,
            (Sampling::Smooth, false) => Sampling::Linear,
            (Sampling::Linear, _) => Sampling::Sharp,
            (Sampling::PixelArt, _) => Sampling::Sharp,
        };
        self.set_sampling(next);
    }

    /// With `display_filter = "pixel-art" | "smooth" | "sharp"` from the text of `opengoc.toml` (the last line
    /// wins; an unknown name is reported and ignored).
    pub fn with_toml(mut self, toml: Option<&str>) -> Settings {
        for (k, v) in toml.unwrap_or("").lines().filter_map(|l| l.split_once('=')) {
            if k.trim() == "display_filter" {
                let v = v.split('#').next().unwrap_or("");
                match Sampling::parse(v) {
                    Some(s) => self.set_sampling(s),
                    None => eprintln!("opengoc.toml display_filter ={v}: expected pixel-art, sharp, smooth or linear"),
                }
            }
        }
        self
    }

    /// With the command-line options applied: `--display integer|fit|stretch` (also `--display=…`), `--smooth` /
    /// `--sharp` / `--linear`, `--display-filter pixel-art|sharp|smooth|linear` (also `=...`; `--sharp` /
    /// `--smooth` / `--linear` also turn the pixel-art filter off), `--fullscreen` / `--windowed`. Later options
    /// win; an unknown name is reported and ignored.
    pub fn with_args(mut self, args: &[String]) -> Settings {
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let filter = match a.as_str() {
                "--display-filter" => it.next().map(String::as_str),
                s => s.strip_prefix("--display-filter="),
            };
            if let Some(f) = filter {
                match Sampling::parse(f) {
                    Some(s) => self.set_sampling(s),
                    None => eprintln!("--display-filter {f}: expected pixel-art, sharp, smooth or linear"),
                }
                continue;
            }
            let mode = match a.as_str() {
                "--display" => it.next().map(String::as_str),
                s => s.strip_prefix("--display="),
            };
            if let Some(m) = mode {
                match ScaleMode::parse(m) {
                    Some(m) => self.mode = m,
                    None => eprintln!("--display {m}: expected integer, fit or stretch"),
                }
                continue;
            }
            match a.as_str() {
                "--smooth" => self.set_sampling(Sampling::Smooth),
                "--linear" => self.set_sampling(Sampling::Linear),
                "--sharp" => self.set_sampling(Sampling::Sharp),
                "--fullscreen" => self.fullscreen = true,
                "--windowed" => self.fullscreen = false,
                _ => {}
            }
        }
        self
    }
}

/// Where the frame goes in the client area: top-left corner and shown size (black around it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The `fw`×`fh` frame's place in a `cw`×`ch` client area (see the module docs).
pub fn layout(cw: i32, ch: i32, fw: i32, fh: i32, mode: ScaleMode) -> Layout {
    let (cw, ch, fw, fh) = (cw.max(1), ch.max(1), fw.max(1), fh.max(1));
    let k = (cw / fw).min(ch / fh);
    let (w, h) = match mode {
        ScaleMode::Stretch => (cw, ch),
        ScaleMode::Integer if k >= 1 => (k * fw, k * fh),
        ScaleMode::Integer | ScaleMode::Fit => {
            if cw as i64 * fh as i64 <= ch as i64 * fw as i64 {
                (cw, (cw as i64 * fh as i64 / fw as i64) as i32)
            } else {
                ((ch as i64 * fw as i64 / fh as i64) as i32, ch)
            }
        }
    };
    let (w, h) = (w.max(1), h.max(1));
    Layout { x: ((cw - w) / 2).max(0), y: ((ch - h) / 2).max(0), w, h }
}

/// A view: the rectangle (x, y, w, h) of the frame that the window shows, scaled to the client area, instead of
/// the whole frame (Fan edition: the organiser's 800×600). `None` when the rectangle is empty or does not lie
/// inside the `fw`×`fh` frame, or is the whole frame (then there is nothing to crop).
pub fn clamp_view(view: Option<(i32, i32, i32, i32)>, fw: i32, fh: i32) -> Option<(i32, i32, i32, i32)> {
    let (x, y, w, h) = view?;
    let ok = w > 0 && h > 0 && x >= 0 && y >= 0 && x + w <= fw && y + h <= fh && (w, h) != (fw, fh);
    ok.then_some((x, y, w, h))
}

/// The layout of a cropped view (see [`clamp_view`]) of `vw`×`vh` pixels in a `cw`×`ch` client area. As
/// [`layout`], except that `Integer` takes the whole factor only from 2x up: where it would give 1x (no gain
/// over the uncropped frame) the view is fitted instead, keeping 4:3.
pub fn view_layout(cw: i32, ch: i32, vw: i32, vh: i32, mode: ScaleMode) -> Layout {
    let k = (cw.max(1) / vw.max(1)).min(ch.max(1) / vh.max(1));
    let mode = if mode == ScaleMode::Integer && k < 2 { ScaleMode::Fit } else { mode };
    layout(cw, ch, vw, vh, mode)
}

/// Client coordinates → frame coordinates for a view whose top-left is `(vx, vy)` in the frame: the view's own
/// [`to_frame`] position plus its origin.
pub fn view_to_frame(l: Layout, vw: i32, vh: i32, vx: i32, vy: i32, x: i32, y: i32) -> (i32, i32) {
    let (gx, gy) = to_frame(l, vw, vh, x, y);
    (gx + vx, gy + vy)
}

/// Client coordinates → frame coordinates (`(x - l.x) * fw / l.w`, rounded down). Outside the shown frame (the
/// black bars, or a captured drag beyond the window) gives values outside 0..fw / 0..fh.
pub fn to_frame(l: Layout, fw: i32, fh: i32, x: i32, y: i32) -> (i32, i32) {
    let gx = ((x - l.x) as i64 * fw as i64).div_euclid(l.w.max(1) as i64);
    let gy = ((y - l.y) as i64 * fh as i64).div_euclid(l.h.max(1) as i64);
    (gx as i32, gy as i32)
}

/// Frame coordinates → client coordinates: the *first* client pixel that shows frame pixel (`fx`, `fy`) under the
/// layout `l`, `l.x + ceil(fx * l.w / fw)` - the exact inverse of [`to_frame`]'s `floor((x - l.x) * fw / l.w)`, so
/// `to_frame(frame_to_client(fx, fy)) == (fx, fy)` wherever the frame pixel is shown at all. The *last* client pixel
/// it covers is [`frame_to_client_last`]. Used where a frame position must become a window position (the system
/// pointer, a window's own popup offset).
pub fn frame_to_client(l: Layout, fw: i32, fh: i32, fx: i32, fy: i32) -> (i32, i32) {
    let ceil_div = |a: i64, b: i64| (a + b - 1).div_euclid(b);
    let x = l.x as i64 + ceil_div(fx as i64 * l.w.max(1) as i64, fw.max(1) as i64);
    let y = l.y as i64 + ceil_div(fy as i64 * l.h.max(1) as i64, fh.max(1) as i64);
    (x as i32, y as i32)
}

/// The *last* client pixel frame pixel (`fx`, `fy`) covers: the column before the next frame pixel's first one, so
/// the pixel's shown width is `frame_to_client_last - frame_to_client + 1` (never 0).
pub fn frame_to_client_last(l: Layout, fw: i32, fh: i32, fx: i32, fy: i32) -> (i32, i32) {
    let (x, y) = frame_to_client(l, fw, fh, fx, fy);
    let (nx, ny) = frame_to_client(l, fw, fh, fx + 1, fy + 1);
    ((nx - 1).max(x), (ny - 1).max(y))
}

/// Whether client point (x, y) lies on the shown frame (not on a black bar).
pub fn inside(l: Layout, x: i32, y: i32) -> bool {
    (l.x..l.x + l.w).contains(&x) && (l.y..l.y + l.h).contains(&y)
}

/// The client size for a new `fw`×`fh` window at `dpi` (96 = 100 %) with at most `avail_w`×`avail_h` client
/// pixels on the monitor (work area minus the window border). `Integer`: the frame at the whole factor of the
/// DPI scale rounded up (150 % → 2×), less while it does not fit, at least 1×. `Fit` / `Stretch`: the frame at
/// the DPI scale, shrunk (keeping 4:3) to fit, at least 1× when even that does not fit.
pub fn initial_client(fw: i32, fh: i32, dpi: u32, avail_w: i32, avail_h: i32, mode: ScaleMode) -> (i32, i32) {
    let (fw, fh, dpi) = (fw.max(1), fh.max(1), dpi.max(1) as i64);
    match mode {
        ScaleMode::Integer => {
            let mut k = ((dpi + 95) / 96).max(1) as i32;
            while k > 1 && (k * fw > avail_w || k * fh > avail_h) {
                k -= 1;
            }
            (k * fw, k * fh)
        }
        ScaleMode::Fit | ScaleMode::Stretch => {
            let (mut w, mut h) = ((fw as i64 * dpi / 96) as i32, (fh as i64 * dpi / 96) as i32);
            if w > avail_w || h > avail_h {
                let l = layout(avail_w, avail_h, fw, fh, ScaleMode::Fit);
                (w, h) = (l.w, l.h);
            }
            (w.max(fw), h.max(fh))
        }
    }
}

/// Mouse presses that began on a black bar: they are not reported, nor is their button held in the polled
/// state, nor is their release, so a bar never acts as a click (also when the pointer then moves onto the frame).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonGate {
    ignored: u8,
}

impl ButtonGate {
    /// A press of `bit` (1 left, 2 right) at a point `inside` the frame or not: whether to report it.
    pub fn press(&mut self, bit: u8, inside: bool) -> bool {
        if inside {
            self.ignored &= !bit;
        } else {
            self.ignored |= bit;
        }
        inside
    }

    /// A release of `bit`: whether to report it (false for a press that began on a bar).
    pub fn release(&mut self, bit: u8) -> bool {
        let report = self.ignored & bit == 0;
        self.ignored &= !bit;
        report
    }

    /// The held buttons as reported (bars' presses masked out).
    pub fn held(&self, buttons: u8) -> u8 {
        buttons & !self.ignored
    }
}

/// Per destination pixel: the first source pixel it covers and that pixel's weight (0..=256; the rest
/// goes to the next source pixel). `smooth` false: always weight 256 (nearest).
fn taps(src: usize, dst: usize, smooth: bool) -> Vec<(u32, u32)> {
    (0..dst)
        .map(|j| {
            // Destination pixel j covers source [j*src/dst, (j+1)*src/dst), in units of 1/dst.
            let (s0, s1) = (j * src, (j + 1) * src);
            let a = s0 / dst;
            let edge = (a + 1) * dst;
            if !smooth || s1 <= edge || a + 1 >= src {
                (a.min(src - 1) as u32, 256)
            } else {
                (a as u32, ((edge - s0) * 256 / src) as u32)
            }
        })
        .collect()
}

/// Per destination pixel: the source pixels it interpolates between and the first one's weight (0..=256), bilinear
/// at the destination pixel's **centre** (`Sampling::Linear`). The centre of destination pixel `j` sits at source
/// position `(j + 0.5) * src / dst - 0.5`; the two source pixels around it are mixed by how near it is to each. At
/// the frame's edges the outer source pixel stands in for both (weight 256), so a 1-pixel-wide source does not
/// read past its end.
fn taps_linear(src: usize, dst: usize) -> Vec<(u32, u32)> {
    if src < 2 {
        return vec![(0, 256); dst];
    }
    (0..dst)
        .map(|j| {
            // centre * 2 * dst = (2j + 1) * src - dst, in units of 1 / (2 * dst) source pixels
            let c = (2 * j as i64 + 1) * src as i64 - dst as i64;
            let den = 2 * dst as i64;
            let i = c.div_euclid(den);
            let rem = c.rem_euclid(den);
            if i < 0 {
                (0, 256)
            } else if i as usize >= src - 1 {
                ((src - 2) as u32, 256)
            } else {
                // weight of source pixel i: 1 - rem / den, in 1/256
                (i as u32, ((den - rem) * 256 / den) as u32)
            }
        })
        .collect()
}

/// How [`Scaler`] reads the source (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TapMode {
    Nearest,
    /// Area-weighted per axis.
    Area,
    /// Bilinear at the destination pixel's centre.
    Linear,
}

impl TapMode {
    fn table(self, src: usize, dst: usize) -> Vec<(u32, u32)> {
        match self {
            TapMode::Nearest => taps(src, dst, false),
            TapMode::Area => taps(src, dst, true),
            TapMode::Linear => taps_linear(src, dst),
        }
    }

    fn code(self) -> u8 {
        match self {
            TapMode::Nearest => 0,
            TapMode::Area => 1,
            TapMode::Linear => 2,
        }
    }
}

/// `p` weighted `wa`/256 over `q` (`wa` 0..=256), channel by channel, rounded (0x00RRGGBB; the top byte is 0). Run
/// 80 b: red and blue in one multiply (each channel's sum stays below 0x10000, so they never carry into each other:
/// the same values as channel by channel, test `blend_is_the_channel_blend`).
#[inline(always)]
fn blend(p: u32, q: u32, wa: u32) -> u32 {
    let wb = 256 - wa;
    let rb = (((p & 0xFF_00FF) * wa + (q & 0xFF_00FF) * wb + 0x80_0080) >> 8) & 0xFF_00FF;
    let g = (((p & 0xFF00) * wa + (q & 0xFF00) * wb + 0x8000) >> 8) & 0xFF00;
    rb | g
}

/// One row of the horizontal pass: the source row `r` at the destination width (`tx`).
fn h_row(r: &[u32], tx: &[(u32, u32)], d: &mut [u32]) {
    #[cfg(target_arch = "x86_64")]
    if crate::pixel_filter::avx2() {
        // SAFETY: the CPU has AVX2 (checked above)
        unsafe { h_row_avx2(r, tx, d) };
        return;
    }
    h_row_body(r, tx, d);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn h_row_avx2(r: &[u32], tx: &[(u32, u32)], d: &mut [u32]) {
    h_row_body(r, tx, d);
}

#[inline(always)]
fn h_row_body(r: &[u32], tx: &[(u32, u32)], d: &mut [u32]) {
    for (o, &(a, wa)) in d.iter_mut().zip(tx) {
        let a = a as usize;
        *o = if wa == 256 { r[a] } else { blend(r[a], r[a + 1], wa) };
    }
}

/// One row of the vertical pass: rows `r0` and `r1` mixed with `r0`'s weight `wa` (0..256).
fn v_row(r0: &[u32], r1: &[u32], wa: u32, o: &mut [u32]) {
    #[cfg(target_arch = "x86_64")]
    if crate::pixel_filter::avx2() {
        // SAFETY: the CPU has AVX2 (checked above)
        unsafe { v_row_avx2(r0, r1, wa, o) };
        return;
    }
    v_row_body(r0, r1, wa, o);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn v_row_avx2(r0: &[u32], r1: &[u32], wa: u32, o: &mut [u32]) {
    v_row_body(r0, r1, wa, o);
}

#[inline(always)]
fn v_row_body(r0: &[u32], r1: &[u32], wa: u32, o: &mut [u32]) {
    for ((d, &p), &q) in o.iter_mut().zip(r0).zip(r1) {
        *d = blend(p, q, wa);
    }
}

/// `f(first row, rows)` on `buf` (rows of `row` values) cut into `threads` bands of whole rows, each band on its
/// own thread (on this one for 1).
fn in_bands(buf: &mut [u32], row: usize, threads: usize, f: impl Fn(usize, &mut [u32]) + Sync) {
    let rows = buf.len() / row.max(1);
    if threads <= 1 || rows < 2 {
        f(0, buf);
        return;
    }
    let band = rows.div_ceil(threads);
    std::thread::scope(|sc| {
        for (i, chunk) in buf.chunks_mut(band * row).enumerate() {
            let f = &f;
            sc.spawn(move || f(i * band, chunk));
        }
    });
}

/// A resampler that keeps its tap tables and scratch rows between frames of the same sizes (one present per
/// frame at full speed: no allocation once warm).
#[derive(Default)]
pub struct Scaler {
    key: (usize, usize, usize, usize, u8),
    tx: Vec<(u32, u32)>,
    ty: Vec<(u32, u32)>,
}

impl Scaler {
    /// Resample a `sw`×`sh` 0x00RRGGBB frame to `dw`×`dh` into `out` (see the module docs).
    #[allow(clippy::too_many_arguments)]
    pub fn run(&mut self, src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize, smooth: bool, out: &mut Vec<u32>) {
        self.run_mode(src, sw, sh, dw, dh, if smooth { TapMode::Area } else { TapMode::Nearest }, out);
    }

    /// [`Scaler::run`] bilinear at the destination pixel's centre ([`Sampling::Linear`]).
    #[allow(clippy::too_many_arguments)]
    pub fn run_linear(&mut self, src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize, out: &mut Vec<u32>) {
        self.run_mode(src, sw, sh, dw, dh, TapMode::Linear, out);
    }

    #[allow(clippy::too_many_arguments)]
    fn run_mode(&mut self, src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize, mode: TapMode, out: &mut Vec<u32>) {
        out.clear();
        if sw == 0 || sh == 0 || dw == 0 || dh == 0 || src.len() < sw * sh {
            return;
        }
        let key = (sw, sh, dw, dh, mode.code());
        if self.key != key || self.tx.len() != dw {
            self.tx = mode.table(sw, dw);
            self.ty = mode.table(sh, dh);
            self.key = key;
        }
        out.reserve(dw * dh);
        if mode == TapMode::Nearest {
            // Nearest: map each needed source row once; a repeated row is a copy of the previous output row.
            let mut prev = usize::MAX;
            for &(a, _) in &self.ty {
                let a = a as usize;
                if a == prev {
                    let start = out.len() - dw;
                    out.extend_from_within(start..start + dw);
                } else {
                    let r = &src[a * sw..(a + 1) * sw];
                    out.extend(self.tx.iter().map(|&(i, _)| r[i as usize]));
                    prev = a;
                }
            }
            return;
        }
        // Run 79 o: in bands of rows on several threads for big pictures (run 80 b: up to 8, was 4); every pixel is
        // worked out as on one thread.
        let threads = crate::pixel_filter::auto_threads(sh * dw + dh * dw);
        out.resize(dw * dh, 0);
        smooth_rows(src, sw, &self.tx, &self.ty, dw, out, threads, |_| true);
    }
}

impl Scaler {
    /// [`Scaler::run`] (smooth) again on a source of which only the rows marked in `dirty` (one per source row)
    /// changed since the last smooth run of the same sizes into the same `out`: only the destination rows that read
    /// a changed row are worked out again, with the same arithmetic, so `out` ends as a full run would leave it
    /// (run 79 o: the pixel-art filter's last step redid the whole 2560 x 1440 picture for a moved mouse pointer;
    /// run 80 b: in bands on several threads when many rows changed, e.g. a new organiser page). Falls back to the
    /// full run when the sizes, `out` or `dirty` do not fit the last run.
    #[allow(clippy::too_many_arguments)]
    pub fn run_dirty(&mut self, src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize, dirty: &[bool], out: &mut Vec<u32>) {
        let key = (sw, sh, dw, dh, TapMode::Area.code());
        if self.key != key || self.tx.len() != dw || self.ty.len() != dh || out.len() != dw * dh || dirty.len() != sh || src.len() < sw * sh {
            self.run(src, sw, sh, dw, dh, true, out);
            return;
        }
        let ty = &self.ty[..];
        let redo = |j: usize| {
            let (a, wa) = ty[j];
            let a = a as usize;
            dirty[a] || (wa != 256 && dirty[a + 1])
        };
        let work = (0..dh).filter(|&j| redo(j)).count() * dw * 3;
        let threads = crate::pixel_filter::auto_threads(work);
        smooth_rows(src, sw, &self.tx, ty, dw, out, threads, redo);
    }
}

/// The destination rows `j` of `out` (rows of `dw`) for which `redo(j)` holds, smooth: the two source rows a row
/// reads (`ty`) at the destination width (`tx`, [`h_row`]), then mixed ([`v_row`]). Run 80 b: each band keeps the
/// last two such rows it made (neighbouring destination rows read the same source rows) instead of a whole picture
/// of them (23 MB for the pixel-art filter's 4096 x 2304 picture at 2560 wide), the same values.
#[allow(clippy::too_many_arguments)]
fn smooth_rows(src: &[u32], sw: usize, tx: &[(u32, u32)], ty: &[(u32, u32)], dw: usize, out: &mut [u32], threads: usize, redo: impl Fn(usize) -> bool + Sync) {
    in_bands(out, dw, threads, |j0, chunk| {
        // two source rows at the destination width, with the source row each holds
        let mut held: [(usize, Vec<u32>); 2] = [(usize::MAX, vec![0; dw]), (usize::MAX, vec![0; dw])];
        let make = |held: &mut [(usize, Vec<u32>); 2], y: usize, keep: usize| -> usize {
            if let Some(k) = held.iter().position(|h| h.0 == y) {
                return k;
            }
            let k = if held[0].0 == keep { 1 } else { 0 };
            h_row(&src[y * sw..(y + 1) * sw], tx, &mut held[k].1);
            held[k].0 = y;
            k
        };
        for (i, o) in chunk.chunks_exact_mut(dw).enumerate() {
            let j = j0 + i;
            if !redo(j) {
                continue;
            }
            let (a, wa) = ty[j];
            let a = a as usize;
            let k0 = make(&mut held, a, usize::MAX);
            if wa == 256 {
                o.copy_from_slice(&held[k0].1);
            } else {
                let k1 = make(&mut held, a + 1, a);
                v_row(&held[k0].1, &held[k1].1, wa, o);
            }
        }
    });
}

/// The whole presentation of a frame at its shown size: [`Scaler`] for sharp / smooth, the pixel-art filter
/// ([`crate::pixel_filter`]) plus a smooth [`Scaler`] for [`Sampling::PixelArt`]. Buffers and tables are kept
/// between frames.
#[derive(Default)]
pub struct Presenter {
    scaler: Scaler,
    /// The pixel-art picture's smooth step (its own: [`Scaler::run_dirty`] needs the rows of its last run).
    up_scaler: Scaler,
    /// The sharp / smooth picture, and which picture the last present gave.
    own: Vec<u32>,
    last: Last,
    filter: crate::pixel_filter::PixelFilter,
    /// The last pixel-art picture scaled to (width, height): kept while the filtered picture does not change.
    scaled: (usize, usize, Vec<u32>),
}

impl Presenter {
    /// Present a `sw`x`sh` 0x00RRGGBB frame at `dw`x`dh` into `out` (a copy of [`Presenter::present`]'s picture).
    #[allow(clippy::too_many_arguments)]
    pub fn run(&mut self, src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize, sampling: Sampling, out: &mut Vec<u32>) {
        let p = self.present(src, sw, sh, dw, dh, sampling);
        out.clear();
        out.extend_from_slice(p);
    }

    /// Present a `sw`x`sh` 0x00RRGGBB frame at `dw`x`dh`: the `dw`x`dh` picture, kept until the next call (and
    /// again by [`Presenter::last`]; run 79 o: no copy of the whole picture per frame).
    pub fn present(&mut self, src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize, sampling: Sampling) -> &[u32] {
        let k = crate::pixel_filter::factor(sw, sh, dw, dh);
        if sampling != Sampling::PixelArt || k < 2 || src.len() < sw * sh {
            // Sharp / smooth / linear exactly as before; pixel-art at the frame's own size or smaller: smooth (at
            // the own size that is the frame itself, done the quicker nearest way).
            match sampling {
                Sampling::Linear => self.scaler.run_linear(src, sw, sh, dw, dh, &mut self.own),
                _ => {
                    let smooth = match sampling {
                        Sampling::Sharp => false,
                        Sampling::Smooth => true,
                        Sampling::PixelArt => (dw, dh) != (sw, sh),
                        Sampling::Linear => unreachable!(),
                    };
                    self.scaler.run(src, sw, sh, dw, dh, smooth, &mut self.own);
                }
            }
            self.last = Last::Own;
            return &self.own;
        }
        self.filter.run(src, sw, sh, k);
        if (sw * k, sh * k) == (dw, dh) {
            // A whole factor: the filtered picture as it is.
            self.last = Last::Filter;
            return self.filter.picture();
        }
        // The rest of the way, smooth (again only for the rows of the filtered picture that changed).
        let (changed, up) = (self.filter.changed(), self.filter.picture());
        let (w0, h0, pic) = &mut self.scaled;
        let done = self.filter.rows_done();
        // another size: the whole picture (run 80 b: many rows new, e.g. a new organiser page, go the changed-rows
        // way too, which now runs on the threads of `Scaler::run` as well)
        if (*w0, *h0) != (dw, dh) || pic.len() != dw * dh || done.len() != sh {
            self.up_scaler.run(up, sw * k, sh * k, dw, dh, true, pic);
            (*w0, *h0) = (dw, dh);
        } else if changed {
            // only the picture rows the filter wrote again (k per source row)
            let dirty: Vec<bool> = done.iter().flat_map(|&d| std::iter::repeat_n(d, k)).collect();
            self.up_scaler.run_dirty(up, sw * k, sh * k, dw, dh, &dirty, pic);
        }
        self.last = Last::Scaled;
        &self.scaled.2
    }

    /// The picture of the last [`Presenter::present`] (empty before the first).
    pub fn last(&self) -> &[u32] {
        match self.last {
            Last::Own => &self.own,
            Last::Filter => self.filter.picture(),
            Last::Scaled => &self.scaled.2,
        }
    }
}

/// Where [`Presenter::last`]'s picture is kept.
#[derive(Default, Clone, Copy)]
enum Last {
    #[default]
    Own,
    Filter,
    Scaled,
}

/// The client picture (`cw`x`ch`, black around the frame) a window with settings `s` shows for a `fw`x`fh`
/// frame (`view`: a cropped view, [`view_layout`]): the headless `--shown WxH` snapshots.
#[allow(clippy::too_many_arguments)]
pub fn shown(src: &[u32], fw: usize, fh: usize, cw: usize, ch: usize, s: &Settings, view: bool) -> Vec<u32> {
    shown_text(src, fw, fh, cw, ch, s, view, (0, 0), None)
}

/// [`shown`] with the frame's sharp text over it. `at`: where the picture's top-left lies in the whole frame (a
/// cropped view).
#[allow(clippy::too_many_arguments)]
pub fn shown_text(src: &[u32], fw: usize, fh: usize, cw: usize, ch: usize, s: &Settings, view: bool, at: (i32, i32), text: Option<&crate::sharptext::Overlay>) -> Vec<u32> {
    let l = if view { view_layout(cw as i32, ch as i32, fw as i32, fh as i32, s.mode) } else { layout(cw as i32, ch as i32, fw as i32, fh as i32, s.mode) };
    let mut pic = Vec::new();
    Presenter::default().run(src, fw, fh, l.w as usize, l.h as usize, s.sampling(), &mut pic);
    if let Some(t) = text {
        t.paint(&mut pic, l.w, l.h, (at.0, at.1, fw as i32, fh as i32));
    }
    let mut out = vec![0u32; cw * ch];
    if pic.len() == (l.w * l.h) as usize {
        for (y, row) in pic.chunks_exact(l.w as usize).enumerate() {
            let o = (l.y as usize + y) * cw + l.x as usize;
            if l.y as usize + y < ch && l.x as usize + row.len() <= cw {
                out[o..o + row.len()].copy_from_slice(row);
            }
        }
    }
    out
}

/// How many times larger than itself a `fw`x`fh` frame is shown in a `cw`x`ch` client area.
pub fn enlargement(cw: i32, ch: i32, fw: i32, fh: i32, mode: ScaleMode) -> f64 {
    let l = layout(cw, ch, fw, fh, mode);
    (f64::from(l.w) / f64::from(fw.max(1))).max(f64::from(l.h) / f64::from(fh.max(1)))
}

/// [`Scaler::run`] with a throw-away scaler.
pub fn resample(src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize, smooth: bool, out: &mut Vec<u32>) {
    Scaler::default().run(src, sw, sh, dw, dh, smooth, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ScaleMode::*;

    const FRAMES: [(i32, i32); 3] = [(640, 480), (800, 600), (1024, 768)];
    /// Client sizes: plain, odd, maximised windows, high-DPI monitors (physical pixels), tiny, and the owner's
    /// usual window (a 1390x1042 client).
    const CLIENTS: [(i32, i32); 19] = [
        (640, 480),
        (1280, 720),
        (1390, 1042),
        (1391, 1043),
        (800, 600),
        (1024, 768),
        (1280, 960),
        (1281, 961),
        (1366, 768),
        (1365, 767),
        (1920, 1017),
        (1920, 1080),
        (2560, 1440),
        (2880, 1800),
        (3840, 2160),
        (333, 999),
        (1, 1),
        // ultrawide (21:9 and 21.5:9) - the pillarbox case at every mode
        (2560, 1080),
        (3440, 1440),
    ];

    /// Run 80 b: the red-and-blue-at-once [`blend`] gives the channel by channel values (every weight, random and
    /// extreme colours).
    #[test]
    fn blend_is_the_channel_blend() {
        let old = |p: u32, q: u32, wa: u32| -> u32 {
            let wb = 256 - wa;
            let ch = |s: u32| (((p >> s) & 0xFF) * wa + ((q >> s) & 0xFF) * wb + 128) >> 8;
            ch(16) << 16 | ch(8) << 8 | ch(0)
        };
        let mut seed = 9u32;
        for wa in 0..=256 {
            for i in 0..500 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let p = (seed ^ seed << 11) & 0xFF_FFFF;
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let q = (seed ^ seed >> 5) & 0xFF_FFFF;
                let (p, q) = match i {
                    0 => (0xFF_FFFF, 0xFF_FFFF),
                    1 => (0, 0xFF_FFFF),
                    2 => (0xFF_FFFF, 0),
                    _ => (p, q),
                };
                assert_eq!(blend(p, q, wa), old(p, q, wa), "{p:06X} {q:06X} {wa}");
            }
        }
    }

    /// Run 80 b: the smooth scaler (rows made per band, threads, the changed-rows way) gives the picture of the plain
    /// two passes over whole pictures it had before (with the channel by channel blend).
    #[test]
    fn smooth_scaler_is_the_two_pass_reference() {
        let old_blend = |p: u32, q: u32, wa: u32| -> u32 {
            let wb = 256 - wa;
            let ch = |s: u32| (((p >> s) & 0xFF) * wa + ((q >> s) & 0xFF) * wb + 128) >> 8;
            ch(16) << 16 | ch(8) << 8 | ch(0)
        };
        let reference = |src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize| -> Vec<u32> {
            let (tx, ty) = (taps(sw, dw, true), taps(sh, dh, true));
            let rows: Vec<u32> = (0..sh)
                .flat_map(|y| {
                    let r = &src[y * sw..(y + 1) * sw];
                    tx.iter().map(move |&(a, wa)| if wa == 256 { r[a as usize] } else { old_blend(r[a as usize], r[a as usize + 1], wa) })
                })
                .collect();
            ty.iter()
                .flat_map(|&(a, wa)| {
                    let a = a as usize;
                    let rows = &rows;
                    (0..dw).map(move |x| if wa == 256 { rows[a * dw + x] } else { old_blend(rows[a * dw + x], rows[(a + 1) * dw + x], wa) })
                })
                .collect()
        };
        let mut seed = 31u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            seed >> 8
        };
        for &(sw, sh, dw, dh) in &[(7, 5, 13, 11), (64, 48, 40, 30), (300, 200, 499, 333), (1000, 700, 640, 437), (2048, 1152, 2560, 1440), (5, 9, 5, 4)] {
            let mut src: Vec<u32> = (0..sw * sh).map(|_| rnd() & 0xFF_FFFF).collect();
            let mut sc = Scaler::default();
            let mut out = Vec::new();
            sc.run(&src, sw, sh, dw, dh, true, &mut out);
            assert_eq!(out, reference(&src, sw, sh, dw, dh), "{sw}x{sh} -> {dw}x{dh}");
            for _ in 0..3 {
                let mut dirty = vec![false; sh];
                for _ in 0..1 + rnd() as usize % (sh / 2 + 1) {
                    let y = rnd() as usize % sh;
                    dirty[y] = true;
                    src[y * sw..(y + 1) * sw].iter_mut().for_each(|p| *p = rnd() & 0xFF_FFFF);
                }
                sc.run_dirty(&src, sw, sh, dw, dh, &dirty, &mut out);
                assert_eq!(out, reference(&src, sw, sh, dw, dh), "{sw}x{sh} -> {dw}x{dh} changed rows");
            }
        }
    }

    #[test]
    fn integer_layout_is_whole_multiples() {
        assert_eq!(layout(1280, 960, 640, 480, Integer), Layout { x: 0, y: 0, w: 1280, h: 960 });
        // Maximised window: whole multiple, centred.
        assert_eq!(layout(1920, 1017, 640, 480, Integer), Layout { x: 320, y: 28, w: 1280, h: 960 });
        assert_eq!(layout(3840, 2160, 800, 600, Integer), Layout { x: 720, y: 180, w: 2400, h: 1800 });
        // Too small for 1×: scaled down to fit (no part cut off).
        assert_eq!(layout(400, 300, 800, 600, Integer), Layout { x: 0, y: 0, w: 400, h: 300 });
        assert_eq!(layout(100, 50, 640, 480, Integer), Layout { x: 17, y: 0, w: 66, h: 50 });
    }

    #[test]
    fn fit_layout_letterboxes_and_pillarboxes() {
        assert_eq!(layout(1920, 1080, 640, 480, Fit), Layout { x: 240, y: 0, w: 1440, h: 1080 });
        assert_eq!(layout(1600, 1200, 800, 600, Fit), Layout { x: 0, y: 0, w: 1600, h: 1200 });
        assert_eq!(layout(1000, 1000, 800, 600, Fit), Layout { x: 0, y: 125, w: 1000, h: 750 });
        // Odd sizes: rounded down, centred (the odd pixel goes to the right / bottom bar).
        assert_eq!(layout(1365, 767, 800, 600, Fit), Layout { x: 171, y: 0, w: 1022, h: 767 });
        assert_eq!(layout(1281, 961, 640, 480, Fit), Layout { x: 0, y: 0, w: 1281, h: 960 });
    }

    #[test]
    fn stretch_layout_fills_the_client() {
        for &(cw, ch) in &CLIENTS {
            assert_eq!(layout(cw, ch, 800, 600, Stretch), Layout { x: 0, y: 0, w: cw, h: ch });
        }
    }

    #[test]
    fn layouts_stay_inside_and_keep_the_aspect() {
        for &(fw, fh) in &FRAMES {
            for &(cw, ch) in &CLIENTS {
                for m in ScaleMode::ALL {
                    let l = layout(cw, ch, fw, fh, m);
                    assert!(l.x >= 0 && l.y >= 0 && l.x + l.w <= cw.max(1) && l.y + l.h <= ch.max(1), "{m:?} {cw}x{ch} {l:?}");
                    if m != Stretch && l.w > 4 {
                        // 4:3 within one pixel of rounding
                        assert!((l.w as i64 * fh as i64 - l.h as i64 * fw as i64).abs() < fw as i64, "{m:?} {cw}x{ch} {l:?}");
                        // centred: the bars differ by at most one pixel
                        assert!((cw - l.w - 2 * l.x).abs() <= 1 && (ch - l.h - 2 * l.y).abs() <= 1, "{m:?} {cw}x{ch} {l:?}");
                    }
                    if m == Fit {
                        // touches two opposite edges
                        assert!(l.w == cw.max(1) || l.h == ch.max(1), "{cw}x{ch} {l:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn mouse_maps_back_to_frame_pixels() {
        let l = layout(1280, 960, 640, 480, Integer);
        assert_eq!(to_frame(l, 640, 480, 0, 0), (0, 0));
        assert_eq!(to_frame(l, 640, 480, 1, 1), (0, 0));
        assert_eq!(to_frame(l, 640, 480, 2, 3), (1, 1));
        assert_eq!(to_frame(l, 640, 480, 1279, 959), (639, 479));
        let f = layout(1920, 1080, 640, 480, Fit);
        assert_eq!(to_frame(f, 640, 480, 239, 0), (-1, 0));
        assert_eq!(to_frame(f, 640, 480, 240, 0), (0, 0));
        assert_eq!(to_frame(f, 640, 480, 960, 540), (320, 240));
        assert_eq!(to_frame(f, 640, 480, 1679, 1079), (639, 479));
        assert_eq!(to_frame(f, 640, 480, 1680, 1079), (640, 479));
        let s = layout(1920, 1080, 800, 600, Stretch);
        assert_eq!(to_frame(s, 800, 600, 1919, 1079), (799, 599));
        assert_eq!(to_frame(s, 800, 600, 959, 539), (399, 299));
    }

    /// Ultrawide and 16:9 clients: the frame stays centred and keeps its aspect, letterboxed above / below a wide
    /// client (16:9 against 4:3) or pillarboxed beside an ultrawide one (21:9), at every mode - and the Integer mode
    /// still gives whole multiples. Pinned with the measured rectangles for the three original frames.
    #[test]
    fn ultrawide_and_wide_clients_stay_centred_and_shaped() {
        for &(cw, ch) in &[(1920, 1080), (2560, 1080), (3440, 1440), (3840, 1600)] {
            for &(fw, fh) in &FRAMES {
                for m in ScaleMode::ALL {
                    let l = layout(cw, ch, fw, fh, m);
                    // no black bar on one axis is smaller than the other: exactly centred both ways
                    assert!(l.x >= 0 && l.y >= 0, "{m:?} {cw}x{ch} {fw}x{fh}: bars off the client");
                    // an odd leftover goes to the right / bottom side (integer division)
                    assert!((cw - (l.x * 2 + l.w)).abs() <= 1, "{m:?} {cw}x{ch} {fw}x{fh}: not centred in x");
                    assert!((ch - (l.y * 2 + l.h)).abs() <= 1, "{m:?} {cw}x{ch} {fw}x{fh}: not centred in y");
                    assert!(l.w <= cw && l.h <= ch, "{m:?} {cw}x{ch} {fw}x{fh}: spills out");
                    if m == ScaleMode::Stretch {
                        assert_eq!((l.w, l.h), (cw, ch));
                    } else if m == ScaleMode::Fit {
                        // the frame's aspect to the pixel of the tighter axis
                        let (num, den) = (l.w as i64 * fh as i64, l.h as i64 * fw as i64);
                        assert!((num - den).abs() <= fw.max(fh) as i64, "{m:?} {cw}x{ch} {fw}x{fh}: aspect {}x{}", l.w, l.h);
                    } else {
                        let k = (cw / fw).min(ch / fh);
                        if k >= 1 {
                            assert_eq!((l.w, l.h), (k * fw, k * fh), "integer {cw}x{ch} {fw}x{fh}");
                        }
                    }
                }
            }
        }
        // the pinned rectangles: a 21:9 client pillarboxes a 4:3 frame, a 16:9 one letterboxes it
        assert_eq!(layout(2560, 1080, 800, 600, Fit), Layout { x: 560, y: 0, w: 1440, h: 1080 });
        assert_eq!(layout(1920, 1080, 640, 480, Fit), Layout { x: 240, y: 0, w: 1440, h: 1080 });
        assert_eq!(layout(1920, 1080, 800, 600, Integer), Layout { x: 560, y: 240, w: 800, h: 600 });
        assert_eq!(layout(3440, 1440, 1024, 768, Fit), Layout { x: 760, y: 0, w: 1920, h: 1440 });
        // a client smaller than the frame: integer falls back to fit (no part of the frame cut off)
        assert_eq!(layout(640, 400, 640, 480, Integer), layout(640, 400, 640, 480, Fit));
        assert_eq!(layout(333, 999, 800, 600, Integer), layout(333, 999, 800, 600, Fit));
    }

    /// The mouse mapping both ways: [`frame_to_client`] is [`to_frame`]'s inverse for every frame pixel's shown
    /// rectangle (the first and last client column / row it covers), the bars map before the frame (negative), and the
    /// covered width is never 0 - all modes and client sizes.
    #[test]
    fn frame_pixels_map_both_ways() {
        for &(fw, fh) in &FRAMES {
            for &(cw, ch) in &CLIENTS {
                for m in ScaleMode::ALL {
                    let l = layout(cw, ch, fw, fh, m);
                    // scaling *down* (a client smaller than the frame) cannot show every frame pixel; the shown
                    // range is the one the layout's corners map to
                    let (fx0, fy0) = to_frame(l, fw, fh, l.x, l.y);
                    let (fx1, fy1) = to_frame(l, fw, fh, l.x + l.w - 1, l.y + l.h - 1);
                    assert!(fx0 == 0 && fy0 == 0, "{m:?} {cw}x{ch}: the origin is the layout's origin");
                    assert!(fx1 >= 0 && fy1 >= 0, "{m:?} {cw}x{ch}: no frame shown");
                    for (fx, fy) in [(0, 0), (1, 0), (0, 1), (fw / 2, fh / 2), (fw - 1, fh - 1), (fw - 1, 0)]
                        .into_iter()
                        .filter(|&(fx, fy)| fx <= fx1 && fy <= fy1)
                    {
                        let (x, y) = frame_to_client(l, fw, fh, fx, fy);
                        let (lx, ly) = frame_to_client_last(l, fw, fh, fx, fy);
                        assert!(inside(l, x, y), "{m:?} {cw}x{ch} {fw}x{fh}: frame {fx},{fy} starts on a bar at {x},{y}");
                        assert!(inside(l, lx, ly), "{m:?} {cw}x{ch}: frame {fx},{fy} ends on a bar at {lx},{ly}");
                        assert!(lx >= x && ly >= y, "{m:?} {cw}x{ch}: empty rectangle for {fx},{fy}");
                        // both ends of the shown rectangle go back to this frame pixel (up-scaled only: a
                        // down-scaled frame pixel can be skipped altogether, and then it has no client pixel)
                        if l.w >= fw && l.h >= fh {
                            assert_eq!(to_frame(l, fw, fh, x, y), (fx, fy), "{m:?} {cw}x{ch} {fw}x{fh}: {fx},{fy} first");
                            assert_eq!(to_frame(l, fw, fh, lx, ly), (fx, fy), "{m:?} {cw}x{ch} {fw}x{fh}: {fx},{fy} last");
                        } else if to_frame(l, fw, fh, x, y) == (fx, fy) {
                            assert_eq!(to_frame(l, fw, fh, lx, ly), (fx, fy), "{m:?} {cw}x{ch} {fw}x{fh}: {fx},{fy} last");
                        }
                    }
                    // the frame's origin is the layout's origin, and the whole layout is covered
                    assert_eq!(frame_to_client(l, fw, fh, 0, 0), (l.x, l.y), "{m:?} {cw}x{ch}");
                    // the last *shown* frame pixel ends at the layout's last client pixel (a downscaled frame
                    // need not show its last pixel at all)
                    let (ex, ey) = frame_to_client_last(l, fw, fh, fx1, fy1);
                    assert_eq!((ex, ey), (l.x + l.w - 1, l.y + l.h - 1), "{m:?} {cw}x{ch}: last pixel");
                    // a bar point is before the frame
                    let (bx, by) = to_frame(l, fw, fh, l.x.saturating_sub(1), l.y.saturating_sub(1));
                    assert!(bx < 0 || by < 0, "{m:?} {cw}x{ch}: the bar mapped into the frame");
                }
            }
        }
    }

    #[test]
    fn bars_are_outside_the_frame() {
        let f = layout(1920, 1080, 640, 480, Fit);
        assert!(!inside(f, 239, 500) && inside(f, 240, 500) && inside(f, 1679, 500) && !inside(f, 1680, 500));
        let l = layout(1920, 1017, 640, 480, Integer);
        assert!(!inside(l, 500, 27) && inside(l, 500, 28) && inside(l, 500, 987) && !inside(l, 500, 988));
        let s = layout(1365, 767, 800, 600, Stretch);
        assert!(inside(s, 0, 0) && inside(s, 1364, 766) && !inside(s, 1365, 0) && !inside(s, -1, 0));
        // A client point maps into the frame exactly when it is inside the layout.
        for &(fw, fh) in &FRAMES {
            for &(cw, ch) in &CLIENTS {
                for m in ScaleMode::ALL {
                    let l = layout(cw, ch, fw, fh, m);
                    for (x, y) in [(l.x - 1, l.y), (l.x, l.y - 1), (l.x + l.w, l.y), (l.x, l.y + l.h), (l.x, l.y), (l.x + l.w - 1, l.y + l.h - 1)] {
                        let (gx, gy) = to_frame(l, fw, fh, x, y);
                        assert_eq!(inside(l, x, y), (0..fw).contains(&gx) && (0..fh).contains(&gy), "{m:?} {cw}x{ch} at {x},{y}");
                    }
                }
            }
        }
    }

    /// The pixel shown at every client point is the frame pixel the mouse maps it to: resample a frame whose
    /// pixels hold their own index and compare with [`to_frame`] (all modes, odd and high-DPI sizes; every
    /// pixel for the smaller clients, a grid for the big ones). Also: the frame's corner pixels are reachable.
    #[test]
    fn shown_pixel_is_the_mapped_pixel() {
        let mut sc = Scaler::default();
        let mut out = Vec::new();
        for &(fw, fh) in &FRAMES {
            let src: Vec<u32> = (0..(fw * fh) as u32).collect();
            for &(cw, ch) in &CLIENTS {
                for m in ScaleMode::ALL {
                    let l = layout(cw, ch, fw, fh, m);
                    sc.run(&src, fw as usize, fh as usize, l.w as usize, l.h as usize, false, &mut out);
                    assert_eq!(out.len(), (l.w * l.h) as usize);
                    let step = if l.w * l.h > 2_000_000 { 7 } else { 1 };
                    let check = |x: i32, y: i32| {
                        let (gx, gy) = to_frame(l, fw, fh, l.x + x, l.y + y);
                        assert_eq!(out[(y * l.w + x) as usize], (gy * fw + gx) as u32, "{m:?} {cw}x{ch} frame {fw} at {x},{y}");
                    };
                    for y in (0..l.h).step_by(step) {
                        for x in (0..l.w).step_by(step) {
                            check(x, y);
                        }
                    }
                    check(l.w - 1, l.h - 1);
                    assert_eq!(out[0], 0);
                    if l.w >= fw && l.h >= fh {
                        // scaled up: the last frame pixel shows in the corner
                        assert_eq!(*out.last().unwrap(), (fw * fh - 1) as u32, "{m:?} {cw}x{ch}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_frame_pixel_is_clickable_when_scaled_up() {
        for &(fw, fh) in &FRAMES {
            for &(cw, ch) in &[(1281, 961), (1365, 767), (2880, 1800), (1920, 1080)] {
                for m in ScaleMode::ALL {
                    let l = layout(cw, ch, fw, fh, m);
                    if l.w < fw || l.h < fh {
                        continue;
                    }
                    let mut seen_x = vec![false; fw as usize];
                    let mut seen_y = vec![false; fh as usize];
                    for x in l.x..l.x + l.w {
                        seen_x[to_frame(l, fw, fh, x, l.y).0 as usize] = true;
                    }
                    for y in l.y..l.y + l.h {
                        seen_y[to_frame(l, fw, fh, l.x, y).1 as usize] = true;
                    }
                    assert!(seen_x.iter().all(|&s| s) && seen_y.iter().all(|&s| s), "{m:?} {cw}x{ch}");
                }
            }
        }
    }

    #[test]
    fn whole_factors_are_nearest_neighbour() {
        let src = vec![1, 2, 3, 4];
        for smooth in [false, true] {
            let mut out = Vec::new();
            resample(&src, 2, 2, 4, 6, smooth, &mut out);
            assert_eq!(out, vec![1, 1, 2, 2, 1, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4, 3, 3, 4, 4, 3, 3, 4, 4]);
        }
    }

    #[test]
    fn fractional_nearest_is_sharp_and_smooth_blends_edges() {
        let src = vec![0x000000, 0xFFFFFF];
        let mut out = Vec::new();
        resample(&src, 2, 1, 3, 1, false, &mut out);
        assert_eq!(out, vec![0x000000, 0x000000, 0xFFFFFF]);
        resample(&src, 2, 1, 3, 1, true, &mut out);
        assert_eq!(out, vec![0x000000, 0x808080, 0xFFFFFF]);
    }

    /// What the pictures look like scaled, as numbers (docs/ui-parity.md "Smooth scaling"): a source of hard vertical
    /// stripes (8 source pixels one colour, 8 the other) at the owner's window sizes, and how wide each filter
    /// spreads the 16 stripe edges of one row. Printed with `--nocapture`
    /// (`cargo test -p platform --lib scaling_uniformity_numbers -- --nocapture`).
    #[test]
    fn scaling_uniformity_numbers() {
        let (sw, sh) = (800usize, 600);
        let (black, white) = (0u32, 0x00FF_FFFFu32);
        let src: Vec<u32> = (0..sw * sh).map(|i| if (i % sw) % 16 < 8 { black } else { white }).collect();
        for (cw, ch) in [(1390usize, 1042usize), (1280, 960), (1024, 768)] {
            let l = layout(cw as i32, ch as i32, sw as i32, sh as i32, ScaleMode::Fit);
            let mut out = Vec::new();
            let mut widths = std::collections::BTreeMap::new();
            for (name, mode) in [("sharp", TapMode::Nearest), ("smooth", TapMode::Area), ("linear", TapMode::Linear)] {
                Scaler::default().run_mode(&src, sw, sh, l.w as usize, l.h as usize, mode, &mut out);
                let row = &out[(l.h as usize / 2) * l.w as usize..][..l.w as usize];
                // each edge: the destination columns between the two stripe colours (neither of them a stripe colour)
                let mut w = Vec::new();
                let mut x = 0;
                while x < row.len() {
                    let c = row[x];
                    while x < row.len() && row[x] == c {
                        x += 1;
                    }
                    if x >= row.len() {
                        break;
                    }
                    // the columns between the two stripe colours: 0 = a hard step (nearest)
                    let other = if c == black { white } else { black };
                    let b0 = x;
                    while x < row.len() && row[x] != c && row[x] != other {
                        x += 1;
                    }
                    w.push(x - b0);
                }
                let mut hist = std::collections::BTreeMap::new();
                for v in &w {
                    *hist.entry(*v).or_insert(0usize) += 1;
                }
                let uniq = hist.len();
                println!("{cw}x{ch} (shown {}x{}) {name:<6} {} edges, blend width {hist:?} ({uniq} distinct)", l.w, l.h, w.len());
                widths.insert(name, hist);
            }
            // At the owner's window an upscaled source pixel is smaller than a shown one: both smooth filters blend
            // every edge over one or two shown columns and never leave a hard step (measured above); the nearest
            // picture has one-column pixels, so its stripes are 1 or 2 shown columns wide.
            let sharp = &widths["sharp"];
            let area = &widths["smooth"];
            let linear = &widths["linear"];
            assert_eq!(sharp.keys().copied().collect::<Vec<_>>(), vec![0], "nearest: every edge a hard step");
            assert!(area.keys().all(|k| *k <= 1), "smooth blends over at most one shown column");
            assert!(linear.keys().all(|k| (1..=2).contains(k)), "linear blends over one or two shown columns");
            if l.w == 1389 {
                // the owner's window (800x600 in a 1390x1042 client): every edge of the area-weighted picture blends
                assert_eq!(area.get(&0), None, "smooth leaves no hard edge at {cw}x{ch}");
            }
        }
    }

    /// [`Sampling::Linear`]'s taps: bilinear at the destination pixel's centre (`taps_linear`), against the
    /// area-weighted ones (`taps`): 4 source pixels shown at 6.
    #[test]
    fn linear_taps_sample_the_pixel_centre() {
        assert_eq!(taps_linear(4, 6), vec![(0, 256), (0, 128), (1, 213), (1, 42), (2, 128), (2, 256)]);
        assert_eq!(taps(4, 6, true), vec![(0, 256), (0, 128), (1, 256), (2, 256), (2, 128), (3, 256)]);
        // A whole factor: the area-weighted filter is the source pixels themselves (the module docs' promise);
        // bilinear stays a 3/4 + 1/4 mix, because the destination pixel's centre sits a quarter of a source pixel
        // beside the source pixel's centre (the usual texel-centre bilinear, soft at every factor).
        assert_eq!(taps(4, 8, true), vec![(0, 256), (0, 256), (1, 256), (1, 256), (2, 256), (2, 256), (3, 256), (3, 256)]);
        assert_eq!(taps_linear(4, 8), vec![(0, 256), (0, 192), (0, 64), (1, 192), (1, 64), (2, 192), (2, 64), (2, 256)]);
        // one source pixel, and the last destination pixel at the right edge: never past the end
        assert_eq!(taps_linear(1, 3), vec![(0, 256); 3]);
        assert_eq!(*taps_linear(3, 5).last().unwrap(), (1, 256));
    }

    #[test]
    fn scaler_reuses_tables_across_sizes() {
        let mut sc = Scaler::default();
        let mut a = Vec::new();
        let mut b = Vec::new();
        let src: Vec<u32> = (0..12).collect();
        for (dw, dh) in [(8, 6), (5, 7), (8, 6), (4, 3)] {
            for smooth in [false, true] {
                sc.run(&src, 4, 3, dw, dh, smooth, &mut a);
                resample(&src, 4, 3, dw, dh, smooth, &mut b);
                assert_eq!(a, b, "{dw}x{dh} {smooth}");
            }
        }
    }

    #[test]
    fn new_window_size_follows_the_dpi() {
        // 100 %: the frame at 1×, any mode.
        for m in ScaleMode::ALL {
            assert_eq!(initial_client(800, 600, 96, 1900, 1000, m), (800, 600));
        }
        // 150 %: Integer 2× when it fits, else 1×; Fit 1.5×.
        assert_eq!(initial_client(800, 600, 144, 2540, 1350, Integer), (1600, 1200));
        assert_eq!(initial_client(800, 600, 144, 1900, 1000, Integer), (800, 600));
        assert_eq!(initial_client(800, 600, 144, 2540, 1350, Fit), (1200, 900));
        // 200 % 4K: 2×; 1024 frame at 200 % on a 1080p-tall work area shrinks to fit.
        assert_eq!(initial_client(800, 600, 192, 3830, 2080, Integer), (1600, 1200));
        assert_eq!(initial_client(800, 600, 192, 3830, 2080, Stretch), (1600, 1200));
        assert_eq!(initial_client(1024, 768, 192, 1900, 1000, Fit), (1333, 1000));
        // Never below 1×.
        assert_eq!(initial_client(1024, 768, 192, 600, 400, Fit), (1024, 768));
        assert_eq!(initial_client(1024, 768, 288, 600, 400, Integer), (1024, 768));
    }

    /// Cost per frame (run by hand: `cargo test --release -p platform scaling_cost -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn scaling_cost() {
        let src: Vec<u32> = (0..800 * 600).map(|i| i * 2654435761u32).collect();
        let mut sc = Scaler::default();
        let mut out = Vec::new();
        for (cw, ch, m, smooth) in [(2560, 1440, Fit, false), (3840, 2160, Fit, false), (3840, 2160, Integer, false), (3840, 2160, Stretch, false), (2560, 1440, Fit, true)] {
            let l = layout(cw, ch, 800, 600, m);
            let t = std::time::Instant::now();
            for _ in 0..100 {
                sc.run(&src, 800, 600, l.w as usize, l.h as usize, smooth, &mut out);
            }
            println!("800x600 -> {}x{} ({m:?}, smooth {smooth}): {:.2} ms per frame", l.w, l.h, t.elapsed().as_secs_f64() * 10.0);
        }
    }

    #[test]
    fn bar_presses_are_ignored_until_released() {
        let mut g = ButtonGate::default();
        // a left press on a bar: not reported, not held, its release not reported
        assert!(!g.press(1, false));
        assert_eq!(g.held(1), 0);
        assert_eq!(g.held(3), 2);
        assert!(!g.release(1));
        assert_eq!(g.held(1), 1);
        // a press on the frame: reported, held, released
        assert!(g.press(2, true));
        assert_eq!(g.held(2), 2);
        assert!(g.release(2));
        // a right press on a bar does not hide a left press on the frame
        assert!(g.press(1, true));
        assert!(!g.press(2, false));
        assert_eq!(g.held(3), 1);
        assert!(g.release(1));
        assert!(!g.release(2));
    }

    #[test]
    fn settings_store_and_args() {
        assert_eq!(Settings::default(), Settings { mode: Fit, smooth: true, linear: false, fullscreen: true, pixel_art: None, pixel_art_offered: false });
        let s = Settings { mode: Stretch, smooth: true, linear: false, fullscreen: true, pixel_art: Some(false), pixel_art_offered: false };
        // Not offered (Legacy): the filter is not stored.
        assert!(s.values().iter().all(|(n, _)| *n != VALUE_FILTER));
        let v: Vec<_> = Settings { pixel_art_offered: true, ..s }.values();
        assert_eq!(Settings::from_stored(|n| v.iter().find(|(k, _)| *k == n).map(|(_, x)| *x)), s);
        let s = Settings { pixel_art: Some(false), ..s };
        assert_eq!(Settings::from_stored(|_| None), Settings::default());
        assert_eq!(Settings::from_stored(|n| (n == VALUE_MODE).then_some(9)).mode, Fit);
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let d = Settings::default();
        assert_eq!(d.with_args(&args(&["game", "--display", "integer"])).mode, Integer);
        assert_eq!(d.with_args(&args(&["--display=Stretch", "--smooth", "--fullscreen"])), s);
        assert_eq!(s.with_args(&args(&["--sharp", "--windowed", "--display", "bogus"])), Settings { mode: Stretch, smooth: false, fullscreen: false, pixel_art: Some(false), ..d });
        for m in ScaleMode::ALL {
            assert_eq!(ScaleMode::parse(m.name()), Some(m));
            assert_eq!(ScaleMode::from_code(m.code()), Some(m));
            assert_eq!(m.next().next().next(), m);
        }
    }

    #[test]
    fn view_clamp() {
        assert_eq!(clamp_view(None, 1920, 1080), None);
        assert_eq!(clamp_view(Some((560, 240, 800, 600)), 1920, 1080), Some((560, 240, 800, 600)));
        assert_eq!(clamp_view(Some((0, 0, 800, 600)), 800, 600), None, "the whole frame");
        assert_eq!(clamp_view(Some((-1, 0, 800, 600)), 1920, 1080), None);
        assert_eq!(clamp_view(Some((1200, 0, 800, 600)), 1920, 1080), None, "beyond the frame");
        assert_eq!(clamp_view(Some((0, 0, 0, 600)), 1920, 1080), None);
    }

    /// The owner's window: about 1904x1000, the organiser 800x600 at the middle of a 1904x1000 frame.
    #[test]
    fn view_fit_fills_the_height() {
        let (cw, ch) = (1904, 1000);
        let l = view_layout(cw, ch, 800, 600, Fit);
        assert_eq!((l.w, l.h), (1333, 1000));
        assert_eq!(l.x, (1904 - 1333) / 2);
        // the old way: the whole frame at 1x, the organiser 800 wide in it
        assert_eq!(layout(cw, ch, cw, ch, Fit).w, cw);
        // the organiser's top-left / bottom-right corners map back onto the rect corners
        let (vx, vy) = ((1904 - 800) / 2, (1000 - 600) / 2);
        assert_eq!(view_to_frame(l, 800, 600, vx, vy, l.x, l.y), (vx, vy));
        let (ex, ey) = view_to_frame(l, 800, 600, vx, vy, l.x + l.w - 1, l.y + l.h - 1);
        assert!((vx + 799..=vx + 800).contains(&ex) && (vy + 598..=vy + 600).contains(&ey), "{ex} {ey}");
        // the middle of the client is the middle of the rect
        assert_eq!(view_to_frame(l, 800, 600, vx, vy, cw / 2, ch / 2), (vx + 400, vy + 300));
    }

    #[test]
    fn view_integer_only_from_2x() {
        // 1904x1000: whole factor 1 = no gain: fitted
        assert_eq!(view_layout(1904, 1000, 800, 600, Integer), layout(1904, 1000, 800, 600, Fit));
        // 1600x1200 and 2560x1440 (k = 2): the whole factor, as the uncropped Integer layout
        assert_eq!(view_layout(1600, 1200, 800, 600, Integer), layout(1600, 1200, 800, 600, Integer));
        let l = view_layout(2560, 1440, 800, 600, Integer);
        assert_eq!((l.w, l.h), (1600, 1200));
        // a view of 1x in a 1x client: unchanged
        let l = view_layout(800, 600, 800, 600, Integer);
        assert_eq!((l.x, l.y, l.w, l.h), (0, 0, 800, 600));
    }

    #[test]
    fn view_stretch_maps_edges() {
        let l = view_layout(1920, 1080, 800, 600, Stretch);
        assert_eq!((l.x, l.y, l.w, l.h), (0, 0, 1920, 1080));
        assert_eq!(view_to_frame(l, 800, 600, 100, 50, 0, 0), (100, 50));
        assert_eq!(view_to_frame(l, 800, 600, 100, 50, 960, 540), (500, 350));
        // outside the client (a captured drag) stays outside the rect
        let (x, _) = view_to_frame(l, 800, 600, 100, 50, -10, 0);
        assert!(x < 100);
    }

    #[test]
    fn view_modes_roundtrip() {
        for mode in [Fit, Integer, Stretch] {
            for (cw, ch) in CLIENTS {
                let l = view_layout(cw, ch, 800, 600, mode);
                // every rect pixel's centre on the screen maps back to that pixel when the scale is a whole one
                if (l.w % 800, l.h % 600) == (0, 0) {
                    let k = l.w / 800;
                    for (px, py) in [(0, 0), (799, 599), (400, 300)] {
                        let sx = l.x + px * k + k / 2;
                        let sy = l.y + py * (l.h / 600) + k / 2;
                        assert_eq!(view_to_frame(l, 800, 600, 560, 240, sx, sy), (560 + px, 240 + py), "{mode:?} {cw}x{ch}");
                    }
                }
            }
        }
    }

    #[test]
    fn pixel_art_filter_option() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let legacy = Settings::default();
        let fan = Settings { pixel_art_offered: true, ..legacy };
        // Default: on in Fan, never in Legacy (whatever is asked for).
        assert_eq!(fan.sampling(), Sampling::PixelArt);
        assert_eq!(legacy.sampling(), Sampling::Smooth);
        for a in [&["--display-filter", "pixel-art"][..], &["--display-filter=xbr"], &["--smooth", "--display-filter", "PIXEL_ART"]] {
            assert_eq!(legacy.with_args(&args(a)).sampling(), Sampling::Smooth);
            assert_eq!(fan.with_args(&args(a)).sampling(), Sampling::PixelArt);
        }
        let l = legacy.with_toml(Some("display_filter = \"pixel-art\""));
        assert_eq!(l.sampling(), Sampling::Smooth);
        assert!(l.values().iter().all(|(n, _)| *n != VALUE_FILTER));
        // Fan: the other names, the toml line, command line over it.
        assert_eq!(fan.with_args(&args(&["--display-filter", "smooth"])).sampling(), Sampling::Smooth);
        assert_eq!(fan.with_args(&args(&["--sharp"])).sampling(), Sampling::Sharp);
        assert_eq!(fan.with_args(&args(&["--display-filter", "bogus"])), fan);
        assert_eq!(fan.with_toml(Some("ui_scale = 2\ndisplay_filter = \"sharp\" # comment\n")).sampling(), Sampling::Sharp);
        assert_eq!(fan.with_toml(Some("display_filter = off")).with_args(&args(&["--display-filter=pixel"])).sampling(), Sampling::PixelArt);
        assert_eq!(fan.with_toml(None), fan);
        // Stored: on / off round trip.
        let off = fan.with_args(&args(&["--display-filter", "smooth"]));
        let v = off.values();
        assert!(v.contains(&(VALUE_FILTER, 0)));
        let back = Settings { pixel_art_offered: true, ..Settings::from_stored(|n| v.iter().find(|(k, _)| *k == n).map(|(_, x)| *x)) };
        assert_eq!(back.sampling(), Sampling::Smooth);
        // Shift+F11: sharp -> smooth -> pixel-art in Fan; sharp -> smooth -> linear in Legacy (smooth the default;
        // linear only by the key, `--display-filter linear` and `display_filter = linear`).
        let mut f = fan;
        let mut seen = Vec::new();
        for _ in 0..4 {
            f.next_sampling();
            seen.push(f.sampling());
        }
        assert_eq!(seen, [Sampling::Sharp, Sampling::Smooth, Sampling::PixelArt, Sampling::Sharp]);
        let mut l = legacy;
        for want in [Sampling::Linear, Sampling::Sharp, Sampling::Smooth, Sampling::Linear] {
            l.next_sampling();
            assert_eq!(l.sampling(), want);
        }
        // linear is stored and read back (it implies smooth)
        let lin = legacy.with_args(&args(&["--display-filter", "linear"]));
        assert_eq!(lin.sampling(), Sampling::Linear);
        let v = lin.values();
        assert_eq!(Settings { linear: true, ..Settings::from_stored(|n| v.iter().find(|(k, _)| *k == n).map(|(_, x)| *x)) }.sampling(), Sampling::Linear);
        assert_eq!(legacy.with_args(&args(&["--linear"])).sampling(), Sampling::Linear);
        for s in [Sampling::Sharp, Sampling::Smooth, Sampling::Linear, Sampling::PixelArt] {
            assert_eq!(Sampling::parse(s.name()), Some(s));
        }
        // "bilinear" stays the area-weighted filter the port has always had
        assert_eq!(Sampling::parse("bilinear"), Some(Sampling::Smooth));
    }

    #[test]
    fn presenter_sharp_and_smooth_are_the_scaler_and_pixel_art_fits_the_layout() {
        let (sw, sh) = (40, 30);
        let src: Vec<u32> = (0..sw * sh).map(|i| if (i % sw + i / sw) % 7 < 3 { 0xFFFFFF } else { 0x102030 }).collect();
        let mut p = Presenter::default();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for (dw, dh) in [(40, 30), (80, 60), (100, 75), (67, 50), (30, 20), (200, 150)] {
            for (smp, smooth) in [(Sampling::Sharp, false), (Sampling::Smooth, true)] {
                p.run(&src, sw, sh, dw, dh, smp, &mut a);
                resample(&src, sw, sh, dw, dh, smooth, &mut b);
                assert_eq!(a, b, "{smp:?} {dw}x{dh}");
            }
            p.run(&src, sw, sh, dw, dh, Sampling::PixelArt, &mut a);
            assert_eq!(a.len(), dw * dh, "{dw}x{dh}");
        }
        // A changed frame, then the first again, kept pictures included: as a fresh presenter.
        let other: Vec<u32> = src.iter().map(|&c| c ^ 0x0F0F0F).collect();
        for f in [&src, &other, &other, &src] {
            p.run(f, sw, sh, 67, 50, Sampling::PixelArt, &mut a);
            Presenter::default().run(f, sw, sh, 67, 50, Sampling::PixelArt, &mut b);
            assert_eq!(a, b);
        }
        // At the frame's own size the filter is off (Fan at UI scale 1 in a window of the frame's size).
        p.run(&src, sw, sh, sw, sh, Sampling::PixelArt, &mut a);
        assert_eq!(a, src);
        // A whole factor: exactly the filter's picture.
        p.run(&src, sw, sh, 2 * sw, 2 * sh, Sampling::PixelArt, &mut a);
        crate::pixel_filter::upscale(&src, sw, sh, 2, &mut b);
        assert_eq!(a, b);
        // shown(): black around the layout (80x60 centred in 100x60).
        let s = Settings { pixel_art_offered: true, ..Settings::default() };
        let pic = shown(&src, sw, sh, 100, 60, &s, false);
        assert_eq!(pic.len(), 100 * 60);
        assert_eq!(pic[0], 0);
        assert_eq!(&pic[10..90], &b[..80]);
    }

    /// Run 79 o: a frame of which only some rows changed (a moved mouse pointer, a blinking caret) goes through the
    /// pixel-art filter's changed rows and the smooth step's dirty rows only; the picture is the one a fresh
    /// presenter gives for that frame, at fractional and whole factors, and `last` is the picture again.
    #[test]
    fn presenter_changed_rows_give_the_full_picture() {
        let (sw, sh) = (64, 48);
        let base: Vec<u32> = (0..sw * sh).map(|i| [0x000000, 0xFFFFFF, 0x806040, 0x2050A0][(i % sw / 3 * 7 + i / sw / 3 * 13) % 4]).collect();
        // a 6x9 "pointer" at a few places, then none, then the whole frame changed
        let at = |x: usize, y: usize| -> Vec<u32> {
            let mut f = base.clone();
            for dy in 0..9 {
                for dx in 0..6 {
                    if x + dx < sw && y + dy < sh {
                        f[(y + dy) * sw + x + dx] = if dx <= dy { 0xFFFFFF } else { 0x000000 };
                    }
                }
            }
            f
        };
        let frames = [base.clone(), at(5, 5), at(9, 6), at(60, 44), at(0, 0), base.clone(), base.iter().map(|&c| c ^ 0x0F0F0F).collect(), at(30, 20)];
        for (dw, dh) in [(80, 60), (100, 75), (128, 96), (150, 113), (200, 150)] {
            let mut p = Presenter::default();
            for (i, f) in frames.iter().enumerate() {
                let got = p.present(f, sw, sh, dw, dh, Sampling::PixelArt).to_vec();
                let mut want = Vec::new();
                Presenter::default().run(f, sw, sh, dw, dh, Sampling::PixelArt, &mut want);
                assert_eq!(got, want, "{dw}x{dh} frame {i}");
                assert_eq!(p.last(), &want[..]);
            }
        }
        // run_dirty against run for marked rows
        let mut s = Scaler::default();
        let mut a = Vec::new();
        s.run(&frames[0], sw, sh, 100, 75, true, &mut a);
        let f = &frames[2];
        let dirty: Vec<bool> = (0..sh).map(|y| f[y * sw..(y + 1) * sw] != frames[0][y * sw..(y + 1) * sw]).collect();
        s.run_dirty(f, sw, sh, 100, 75, &dirty, &mut a);
        let mut b = Vec::new();
        resample(f, sw, sh, 100, 75, true, &mut b);
        assert_eq!(a, b);
    }

    /// The cost per frame of the presenter at full-HD sizes (`cargo test --release -p platform bench_presenter
    /// -- --ignored --nocapture`).
    #[test]
    fn the_stored_view_size_round_trips() {
        for v in [None, Some((1280, 720)), Some((3840, 2160)), Some((7680, 4320))] {
            assert_eq!(view_size_from_code(view_size_code(v)), v);
        }
        assert_eq!([800 << 16 | 600, 9000 << 16 | 900, u32::MAX].map(view_size_from_code), [None; 3]);
    }

    #[test]
    #[ignore]
    fn bench_presenter() {
        let mut seed = 1u32;
        let mut src = Vec::new();
        for (fw, fh, dw, dh) in [(1920, 1080, 1920, 1080), (960, 540, 1920, 1080), (952, 500, 1904, 1000), (800, 600, 1333, 1000), (1920, 1080, 3840, 2160), (2048, 1152, 2560, 1440), (800, 600, 1920, 1440)] {
            src.clear();
            // blocky picture: 3x3 blocks of a small palette with stairs
            for i in 0..fw * fh {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let (x, y) = (i % fw, i / fw);
                let c = (x / 3 * 7 + y / 3 * 13 + ((seed >> 29) == 0) as usize) % 4;
                src.push([0x000000, 0xFFFFFF, 0x806040, 0x2050A0][c]);
            }
            let mut p = Presenter::default();
            let mut out = Vec::new();
            for smp in [Sampling::Sharp, Sampling::Smooth, Sampling::PixelArt] {
                p.run(&src, fw, fh, dw, dh, smp, &mut out);
                let t = std::time::Instant::now();
                let n = 10;
                for _ in 0..n {
                    p.run(&src, fw, fh, dw, dh, smp, &mut out);
                }
                println!("{fw}x{fh} -> {dw}x{dh} {smp:?}: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
            }
            // pixel-art, every frame new (alternating with a copy shifted by a pixel) and a 20-row pointer change
            let moved: Vec<u32> = src.chunks_exact(fw).flat_map(|r| r[1..].iter().chain(&r[..1])).copied().collect();
            let t = std::time::Instant::now();
            for i in 0..6 {
                std::hint::black_box(p.present(if i % 2 == 0 { &moved } else { &src }, fw, fh, dw, dh, Sampling::PixelArt));
            }
            let new = t.elapsed().as_secs_f64() * 1000.0 / 6.0;
            let mut ptr = src.clone();
            let t = std::time::Instant::now();
            for i in 0..20 {
                ptr.copy_from_slice(&src);
                for y in 100 + i..120 + i {
                    ptr[y * fw + 200 + 4 * i..y * fw + 212 + 4 * i].fill(0xFFFFFF);
                }
                std::hint::black_box(p.present(&ptr, fw, fh, dw, dh, Sampling::PixelArt));
            }
            println!("{fw}x{fh} -> {dw}x{dh} PixelArt: {new:.2} ms per new frame, {:.2} ms per moved pointer", t.elapsed().as_secs_f64() * 1000.0 / 20.0);
        }
    }
}
