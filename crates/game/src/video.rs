// SPDX-License-Identifier: GPL-3.0-or-later
//! The Smacker videos (formats::smk) as the original's player shows them (run 35 J; docs/systems/frontend.md
//! "Videos").
//!
//! The player object (0x6B80A0, 0x301C bytes) opens a file with `SmackOpen` (0x6B81A0: files up to 1024×768; the
//! screen is cleared to black (0x5D08F0) and the video's palette set), and each step (0x6B83B0) decodes the next
//! frame when `SmackWait` says its time has come and blits the changed rectangles to the screen at the top-left —
//! a 240-line video (the 320×240 cut scenes) stretched to double size —, sets the new palette, and closes the file
//! after the last frame. Esc or the left mouse button (the DirectInput states `DAT_008FCC11` / `0x7B3B70`) ends it
//! at the next step. 0x6B8730 is the same step without the wait and without Esc / mouse: the loading animation
//! `Video\City<res>.smk` advances one frame per call while the game loads (0x72BA90) or restores its surfaces after
//! the window comes back (0x72D4E0).
//!
//! Where they play: program states 3 / 4 the opening video then `Intro.smk` (each skippable; not for a lobby
//! launch 0x72E170), Credits (0x649BB0, `Video\Cut\Credits.smk` between two palette fades), the ending of state
//! 11 / 12 (0x72C570, `Video\Cut\<ending>.smk`), the loading animation at the game's start (0x72BA90: two frames,
//! a third later, one second's wait, a fade) and at each focus return (0x72D4E0: the twenty frames during the
//! restore, then a fade). The sound (one track, 11 025 Hz) goes through the game's DirectSound object
//! (`SmackSoundUseDirectSound`), so the wave-out volume (the Volume panel's sound effects level) applies.
//!
//! `Palette_fade_out` 0x5D0030(step) takes `step` from every palette component each vertical blank until all are
//! 0; the port scales its RGB frame the same way, one step per 1/60 s.

use crate::gfx::Frame;
use formats::smk::{Decoder, Smk};
use platform::window::{Event, Window};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How a played video ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// After its last frame.
    Done,
    /// Esc or the left mouse button.
    Skipped,
    /// The window was closed.
    Closed,
}

/// An open video (0x6B81A0).
pub struct Video {
    d: Decoder<Smk>,
    /// Track 1's sound, unpacked whole.
    pub sound: Option<platform::audio::Pcm>,
}

impl Video {
    /// Discover the intro clip as the longest SMK in the installed cut-scene directory, without baking its
    /// installed filename into the program.
    pub fn opening_paths(g: &formats::GameDir) -> Vec<String> {
        g.path_cat(formats::AssetCategory::Video, "Video/Cut").map_or_else(|_| Vec::new(), |path| opening_paths_in(&path))
    }

    /// Opens `path` (game-relative, `\` or `/`); `None` without the file, for a bad one or one larger than
    /// 1024×768 (0x6B81A0).
    pub fn open(g: &formats::GameDir, path: &str) -> Option<Video> {
        let data = g.read_cat(formats::AssetCategory::Video, &path.replace('\\', "/")).ok()?;
        let smk = Smk::parse(data).map_err(|e| eprintln!("{path}: {e}")).ok()?;
        if smk.width > 1024 || smk.height > 768 {
            return None;
        }
        let sound = smk.tracks[0].and_then(|t| {
            let s = smk.audio(0).ok()?;
            (!s.is_empty() && !t.stereo).then(|| platform::audio::Pcm { samples: s.into(), rate: t.rate })
        });
        Some(Video { d: smk.into_decoder(), sound })
    }

    #[cfg(test)]
    pub fn frames(&self) -> u32 {
        self.d.smk().frames
    }

    /// The time of one frame.
    pub fn frame_time(&self) -> Duration {
        Duration::from_micros(u64::from(self.d.smk().frame_us))
    }

    /// Decodes the next frame; false after the last one (the player closes the file then).
    pub fn step(&mut self) -> bool {
        matches!(self.d.next_frame(), Ok(Some(_)))
    }

    /// The current frame on `f` at the top-left, a 240-line video doubled (0x6B83B0's stretched blit).
    pub fn draw(&self, f: &mut Frame) {
        self.draw_at(f, 0, 0);
    }

    /// [`Video::draw`] with the top-left corner at (`ox`, `oy`) (`ox`, `oy` >= 0; the Fan edition's centred loading
    /// video, run 71 b).
    pub fn draw_at(&self, f: &mut Frame, ox: i32, oy: i32) {
        let (w, h) = (self.d.smk().width as i32, self.d.smk().height as i32);
        let k = if h == 240 { 2 } else { 1 };
        let pal: Vec<u32> = self.d.palette.iter().map(|c| u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])).collect();
        for y in 0..(h * k).min(f.h - oy) {
            let src = &self.d.pixels[((y / k) * w) as usize..((y / k) * w + w) as usize];
            let row = ((y + oy) * f.w + ox) as usize;
            for x in 0..(w * k).min(f.w - ox) {
                f.px[row + x as usize] = pal[usize::from(src[(x / k) as usize])];
            }
        }
    }
}

#[derive(Debug)]
struct OpeningClip {
    path: PathBuf,
    frames: u32,
}

fn opening_paths_in(cut_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(cut_dir) else { return Vec::new() };
    let mut files: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("smk"))).collect();
    files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());

    let intro = files.into_iter().filter_map(|path| {
        let mut file = std::fs::File::open(&path).ok()?;
        let mut header = [0; 16];
        file.read_exact(&mut header).ok()?;
        if &header[..4] != b"SMK2" { return None; }
        let frames = u32::from_le_bytes(header[12..16].try_into().unwrap());
        (frames != 0).then_some(OpeningClip { path, frames })
    }).max_by_key(|c| c.frames);
    intro.map(|c| vec![format!("Video/Cut/{}", c.path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())]).unwrap_or_default()
}

/// One `Palette_fade_out` step on an RGB frame: every component down by `step` (not below 0); false when all were
/// 0 already.
pub fn fade_step(px: &mut [u32], step: u32) -> bool {
    let mut any = false;
    for p in px.iter_mut() {
        if *p & 0xFF_FFFF != 0 {
            any = true;
            let c = |s: u32| ((*p >> s) & 0xFF).saturating_sub(step) << s;
            *p = c(16) | c(8) | c(0);
        }
    }
    any
}

/// `Palette_fade_out(step)` 0x5D0030 on the frame last shown: one step per vertical blank (1/60 s) until black.
pub fn fade_out(win: &Window, f: &mut Frame, step: u32) {
    let t0 = Instant::now();
    let mut n = 0u32;
    // the sharp text fades with the pixels it stands on
    let mut text = f.text_overlay();
    f.sharp = None;
    loop {
        let mut more = fade_step(&mut f.px, step);
        if let Some(t) = &mut text {
            let mut lit = false;
            t.recolour(|c| {
                let mut c = [c];
                lit |= fade_step(&mut c, step);
                c[0]
            });
            more |= lit;
        }
        if !more {
            break;
        }
        n += 1;
        match &text {
            Some(t) => {
                win.present_text(&f.px, f.w as u32, f.h as u32, Some(t.clone()));
            }
            None => win.present(f.px.clone(), f.w as u32, f.h as u32),
        }
        let _ = win.poll_events(false);
        let due = t0 + Duration::from_micros(16_667 * u64::from(n));
        if let Some(d) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(d);
        }
        if !win.is_open() {
            return;
        }
    }
    win.present(f.px.clone(), f.w as u32, f.h as u32);
}

/// Plays a video to its end in `win` (frame `f`, cleared to black first): 0x6B81A0 then 0x6B83B0 until it
/// returns false. The sound goes to `out` (none: silent). Esc or the left button ends it when `skip`.
pub fn play(win: &Window, f: &mut Frame, mut v: Video, out: Option<&platform::audio::AudioOut>, skip: bool) -> End {
    f.px.fill(0);
    f.sharp = None;
    let voice = match (out, &v.sound) {
        (Some(o), Some(p)) => Some(o.mixer().play(p, 0, 0, false)),
        _ => None,
    };
    let stop = |e: End| {
        if let (Some(o), Some(id)) = (out, voice) {
            o.mixer().stop(id);
        }
        e
    };
    let t0 = Instant::now();
    let ft = v.frame_time();
    let mut held = false;
    let mut n = 0u32;
    loop {
        for e in win.poll_events(false) {
            match e {
                Event::Closed => return stop(End::Closed),
                Event::Key(0x1B) => held = true,
                Event::Click(_, _, false) => held = true,
                Event::Mouse(_, _, b) => held = b & 1 != 0,
                _ => {}
            }
        }
        if !win.is_open() {
            return stop(End::Closed);
        }
        if skip && held {
            return stop(End::Skipped);
        }
        // `SmackWait`: frame n is due n frame times after the first
        let due = t0 + ft * n;
        let now = Instant::now();
        if now < due {
            std::thread::sleep((due - now).min(Duration::from_millis(5)));
            continue;
        }
        if !v.step() {
            return stop(End::Done);
        }
        n += 1;
        v.draw(f);
        win.present(f.px.clone(), f.w as u32, f.h as u32);
    }
}

/// One screen refresh: the loading animation's frames are put up by `Screen_flip` 0x5CF990 (`IDirectDrawSurface::
/// Flip(NULL, DDFLIP_WAIT)`), which waits for the vertical blank; 60 Hz stands in for the monitor's rate.
const REFRESH: Duration = Duration::from_micros(16_667);

/// The loading animation `Video\City<res>.smk` (0x72BA90 / 0x72D4E0). Its frames are not paced by the video:
/// `Video_frame` 0x6B8730 decodes the next frame, blits it and flips (no `SmackWait`), and the loaders call it
/// between their jobs (0x72BA90: frames 1 and 2 right after opening, frame 3 after the city is made, then a
/// 1-second busy wait and `Palette_fade_out(5)`; 0x72D4E0: twenty frames among the restore jobs, then the fade).
/// So the pace is the loading jobs' (and at least one screen refresh a frame): [`Loading::frame`] shows the next
/// frame at once, no sooner than one refresh after the last.
pub struct Loading {
    v: Video,
    shown: Option<Instant>,
    /// Where the video's top-left corner goes (0, 0 at the original's sizes).
    at: (i32, i32),
}

/// The loading video for a `w` x `h` screen and its top-left corner: `Video\City<w>.smk` at (0, 0) at the
/// original's 640 / 800 / 1024 sizes; at a Fan edition size (docs/fan_hires.md, run 71 b) the biggest of the three
/// (1024×768, 800×600, 640×480) that fits, centred on black.
pub fn loading_video(w: i32, h: i32) -> (String, (i32, i32)) {
    let (vw, vh) = [(1024, 768), (800, 600), (640, 480)].into_iter().find(|&(vw, vh)| vw <= w && vh <= h).unwrap_or((640, 480));
    (format!("Video/City{vw}.smk"), (((w - vw) / 2).max(0), ((h - vh) / 2).max(0)))
}

impl Loading {
    pub fn open(g: &formats::GameDir, f: &mut Frame) -> Option<Loading> {
        let (path, at) = loading_video(f.w, f.h);
        let v = Video::open(g, &path)?;
        f.px.fill(0);
        Some(Loading { v, shown: None, at })
    }

    /// 0x6B8730: the next frame on the screen (none past the last: the original closes the video there).
    pub fn frame(&mut self, win: &Window, f: &mut Frame) {
        if let Some(t) = self.shown {
            let due = t + REFRESH;
            let now = Instant::now();
            if now < due {
                std::thread::sleep(due - now);
            }
        }
        if !self.v.step() {
            return;
        }
        self.v.draw_at(f, self.at.0, self.at.1);
        win.present(f.px.clone(), f.w as u32, f.h as u32);
        let _ = win.poll_events(false);
        self.shown = Some(Instant::now());
    }

    /// The end: `hold` (0x72BA90's `GetTickCount` loop of 1000 ms), then `Palette_fade_out(5)`.
    pub fn finish(self, win: &Window, f: &mut Frame, hold: Duration) {
        std::thread::sleep(hold);
        fade_out(win, f, 5);
    }
}

/// The focus return's animation (0x72D4E0): its twenty frames among the restore jobs, then the fade.
pub fn loading(win: &Window, g: &formats::GameDir, f: &mut Frame, steps: u32, hold: Duration) {
    let Some(mut l) = Loading::open(g, f) else { return };
    for _ in 0..steps {
        l.frame(win, f);
        if !win.is_open() {
            return;
        }
    }
    l.finish(win, f, hold);
}

/// The loading bitmap of 0x62F890: `Graphics\Prison<res>.bmp` while the player's boss is in prison (player gang
/// `+0x84` bit 7), else `Graphics\Loading<res>.bmp` (640 for any width but 800 / 1024).
pub fn loading_bitmap(width: i32, boss_in_prison: bool) -> String {
    let res = match width {
        800 => "800",
        1024 => "1024",
        // a Fan edition screen wider than 1024 (docs/fan_hires.md): the 1024 picture, centred by `draw_loading`
        w if w > 1024 => "1024",
        _ => "640",
    };
    format!("Graphics/{}{res}.bmp", if boss_in_prison { "Prison" } else { "Loading" })
}

/// A layer switch, `UI_enter_organiser` 0x738AA0 (the week-end box's OK) and the organiser's leave state 7 after
/// the streets button (0x5E4500 / 0x5E4FE0): `Palette_fade_out(10)` of the screen shown last, then the loading
/// bitmap drawn with its palette (0x62C4D0 / 0x62C960; the game palette 0x62CB30 is loaded after it) while the
/// other layer is made. It stays on the screen until the next frame is drawn (the original's layer loads its sprite
/// files meanwhile; the port's are loaded already).
///
/// `screen` is the size the loading picture is drawn at: the frame's own, or (BUGS.md GU32, a scaled UI) the UI
/// layer's logical frame, which the display then scales to the window like any frame, so the picture fills the
/// window's height instead of sitting at 1024x768 in the middle of a larger frame.
pub fn layer_switch(win: &Window, g: &formats::GameDir, f: &mut Frame, w: &sim::world::World, player: usize, screen: (i32, i32)) {
    fade_out(win, f, 10);
    let mut small = (screen != (f.w, f.h)).then(|| Frame::new(screen.0.max(1), screen.1.max(1)));
    let pic = small.as_mut().unwrap_or(f);
    if draw_loading_bitmap(g, pic, w, player) {
        win.present(pic.px.clone(), pic.w as u32, pic.h as u32);
    }
}

/// Leaving a game for the front end (run 36 G2). `fade_first`: the organiser's Quit Game (leave state 7 of 0x5E4500
/// with the quit flag `+0x45F8`) and the options page's new city in a game with an objective text (0x7045F0) both
/// call `Palette_fade_out(5)` before they set game `+0x16D0`; a weekly turn that ended the game sets it without a
/// fade. Then program state 11, `App_game_over` 0x72C570: `UI_show_loading_bitmap` 0x62F890 (while the game still
/// exists, so `Prison<res>.bmp` if the boss is in prison) drawn by 0x62C4D0 / 0x62C960, `Palette_load_game`
/// 0x62CB30 (game.pal equals the loading bitmaps' palettes but for the colour key 0), game state is dropped, then
/// `Palette_fade_out(5)` (the display 0x7C0004 always exists) before the front end's 640x480 logical frame.
/// `screen`: as [`layer_switch`]'s.
pub fn leave_game(win: &Window, g: &formats::GameDir, f: &mut Frame, w: &sim::world::World, player: usize, fade_first: bool, screen: (i32, i32)) {
    if fade_first {
        fade_out(win, f, 5);
    }
    let mut small = (screen != (f.w, f.h)).then(|| Frame::new(screen.0.max(1), screen.1.max(1)));
    let pic = small.as_mut().unwrap_or(f);
    if draw_loading_bitmap(g, pic, w, player) {
        win.present(pic.px.clone(), pic.w as u32, pic.h as u32);
    }
    fade_out(win, pic, 5);
}

/// Draws the loading bitmap of 0x62F890 (top-left, in its own palette) into `f`; false when it cannot be read.
pub fn draw_loading_bitmap(g: &formats::GameDir, f: &mut Frame, w: &sim::world::World, player: usize) -> bool {
    let prison = w.obj(w.gangs[player].boss).data.hood_base().is_some_and(|h| h.flags & 0x80 != 0);
    draw_loading(g, f, prison)
}

/// [`draw_loading_bitmap`] with the prison choice made.
fn draw_loading(g: &formats::GameDir, f: &mut Frame, prison: bool) -> bool {
    let Some(b) = g.read_cat(formats::AssetCategory::UiArt, &loading_bitmap(f.w, prison)).ok().and_then(|d| formats::bmp::parse(&d).ok()) else { return false };
    let pal: Vec<u32> = b.palette.0.iter().map(|c| u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b)).collect();
    // centred on a screen bigger than the picture (Fan edition; 0 at the original's sizes, where they match)
    let (ox, oy) = (((f.w - b.w as i32) / 2).max(0), ((f.h - b.h as i32) / 2).max(0));
    if ox > 0 || oy > 0 {
        f.fill(0, 0, f.w, f.h, 0);
    }
    for y in 0..(b.h as i32).min(f.h - oy) {
        for x in 0..(b.w as i32).min(f.w - ox) {
            f.px[((y + oy) * f.w + x + ox) as usize] = pal.get(usize::from(b.pixels[y as usize * b.w + x as usize])).copied().unwrap_or(0);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Option<formats::GameDir> {
        let g = formats::GameDir::locate(&[]).ok()?;
        g.path("Video").exists().then_some(g)
    }

    #[test]
    fn missing_pack_video_is_skipped() {
        let root = std::env::temp_dir().join(format!("opengoc-no-video-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let game = formats::GameDir::new(&root).with_pack(root.join("pack"), true);
        assert!(Video::open(&game, "Video/missing.smk").is_none());
        assert!(Video::opening_paths(&game).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn opening_videos_are_discovered_by_media_properties() {
        let root = std::env::temp_dir().join(format!("opengoc-opening-videos-{}", std::process::id()));
        let cut = root.join("Video/Cut");
        std::fs::create_dir_all(&cut).unwrap();
        let write_header = |name: &str, width: u32, height: u32, frames: u32| {
            let mut h = [0; 16];
            h[..4].copy_from_slice(b"SMK2");
            h[4..8].copy_from_slice(&width.to_le_bytes());
            h[8..12].copy_from_slice(&height.to_le_bytes());
            h[12..16].copy_from_slice(&frames.to_le_bytes());
            std::fs::write(cut.join(name), h).unwrap();
        };
        write_header("wide.smk", 640, 480, 10);
        write_header("short.smk", 320, 240, 20);
        write_header("long.smk", 320, 240, 200);
        assert_eq!(opening_paths_in(&cut), ["Video/Cut/long.smk"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn installed_intro_clip_is_discovered_by_duration() {
        let Some(g) = game() else { return };
        let paths = Video::opening_paths(&g);
        assert_eq!(paths.len(), 1);
        let intro = Video::open(&g, &paths[0]).expect("discovered intro clip");
        assert!(intro.frames() > 0);
    }

    #[test]
    fn loading_bitmaps() {
        assert_eq!(loading_bitmap(800, false), "Graphics/Loading800.bmp");
        assert_eq!(loading_bitmap(1024, true), "Graphics/Prison1024.bmp");
        assert_eq!(loading_bitmap(640, false), "Graphics/Loading640.bmp");
        if let Some(g) = game() {
            for w in [640, 800, 1024] {
                for p in [false, true] {
                    let b = formats::bmp::parse(&g.read(&loading_bitmap(w, p)).unwrap()).unwrap();
                    assert_eq!(b.w as i32, w);
                }
            }
        }
    }

    /// The leave / layer-switch bitmap fills the frame of its resolution in its own palette (game.pal but entry 0).
    #[test]
    fn loading_bitmap_drawn() {
        let Some(g) = game() else { return };
        for (w, h) in [(640, 480), (800, 600), (1024, 768)] {
            let mut f = Frame::new(w, h);
            assert!(draw_loading(&g, &mut f, false));
            let b = formats::bmp::parse(&g.read(&loading_bitmap(w, false)).unwrap()).unwrap();
            for (x, y) in [(0, 0), (w / 2, h / 2), (w - 1, h - 1)] {
                let c = b.palette.0[usize::from(b.pixels[y as usize * b.w + x as usize])];
                assert_eq!(f.px[(y * w + x) as usize], u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b));
            }
            assert!(f.px.iter().filter(|&&p| p != 0).count() > (w * h / 4) as usize);
        }
    }

    #[test]
    fn fade_steps_to_black() {
        let mut px = vec![0x00FF_8004, 0, 0x0000_0A00];
        assert!(fade_step(&mut px, 5));
        assert_eq!(px, [0x00FA_7B00, 0, 0x0000_0500]);
        let mut n = 1;
        while fade_step(&mut px, 5) {
            n += 1;
        }
        // 255 / 5 = 51 steps, the last one a no-op check
        assert_eq!((n, px.iter().all(|&p| p == 0)), (51, true));
    }

    /// The cut scenes are doubled to 640×480 (top-left), the City animation fills its screen; the sound is the
    /// video's length. Writes `video_*.png` (cut-scene, prison and City frames).
    #[test]
    fn frames_on_screen() {
        let Some(g) = game() else { return };
        for (path, at, (fw, fh)) in [("Video/Cut/prison.smk", 60, (640, 480)), ("Video/City800.smk", 20, (800, 600))] {
            let mut v = Video::open(&g, path).expect(path);
            for _ in 0..at {
                assert!(v.step());
            }
            let mut f = Frame::new(fw, fh);
            v.draw(&mut f);
            // the whole screen covered: no pixel left at the clear colour in both bottom corners' rows is unlikely,
            // so check that the bottom-right quarter has some picture
            let q: usize = (fh as usize / 2..fh as usize).map(|y| (fw as usize / 2..fw as usize).filter(|&x| f.px[y * fw as usize + x] != 0).count()).sum();
            assert!(q > 1000, "{path}: picture in the bottom-right quarter");
            let name = path.rsplit('/').next().unwrap().to_lowercase().replace(".smk", "");
            let _ = std::fs::write(std::env::temp_dir().join(format!("video_{name}.png")), platform::png::encode(&f.px, fw as usize, fh as usize));
            if let Some(p) = &v.sound {
                let secs = p.samples.len() as f64 / f64::from(p.rate);
                let want = f64::from(v.frames()) * v.frame_time().as_secs_f64();
                assert!((secs - want).abs() < 1.0, "{path}: {secs} s of sound for {want} s");
            }
        }
    }

    /// Run 71 b: the loading video of each screen: the original's own at 640 / 800 / 1024 (top-left), at a Fan
    /// edition size the biggest that fits, centred; `City1024.smk` drawn centred at 1920×1080 leaves the borders black.
    #[test]
    #[cfg(feature = "fan-edition")]
    fn loading_video_at_fan_sizes() {
        assert_eq!(loading_video(640, 480), ("Video/City640.smk".to_string(), (0, 0)));
        assert_eq!(loading_video(800, 600), ("Video/City800.smk".to_string(), (0, 0)));
        assert_eq!(loading_video(1024, 768), ("Video/City1024.smk".to_string(), (0, 0)));
        assert_eq!(loading_video(1920, 1080), ("Video/City1024.smk".to_string(), (448, 156)));
        assert_eq!(loading_video(1280, 720), ("Video/City800.smk".to_string(), (240, 60)));
        assert_eq!(loading_video(1366, 768), ("Video/City1024.smk".to_string(), (171, 0)));
        assert_eq!(loading_video(800, 900), ("Video/City800.smk".to_string(), (0, 150)));
        let Some(g) = game() else { return };
        let (path, (ox, oy)) = loading_video(1920, 1080);
        let mut v = Video::open(&g, &path).expect("City1024.smk");
        for _ in 0..20 {
            assert!(v.step());
        }
        let mut f = Frame::new(1920, 1080);
        v.draw_at(&mut f, ox, oy);
        let lit = |x0: i32, y0: i32, w: i32, h: i32| (y0..y0 + h).map(|y| (x0..x0 + w).filter(|&x| f.px[(y * f.w + x) as usize] != 0).count()).sum::<usize>();
        assert_eq!(lit(0, 0, ox, 1080) + lit(ox + 1024, 0, 1920 - ox - 1024, 1080) + lit(ox, 0, 1024, oy) + lit(ox, oy + 768, 1024, 1080 - oy - 768), 0);
        assert!(lit(ox, oy, 1024, 768) > 1000);
        let _ = std::fs::write(std::env::temp_dir().join("video_city1024_fan.png"), platform::png::encode(&f.px, 1920, 1080));
    }
}
