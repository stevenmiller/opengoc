// SPDX-License-Identifier: GPL-3.0-or-later
//! The Game Options page's **Volume** and **CD player** panels (docs/systems/audio.md §8): drawn by
//! `Org_draw_options` 0x4780F0, pressed by `OrgOptions_press` 0x5EBCF0, updated by `OrgOptions_update` 0x5EC440, hit
//! test 0x592450; records `+0x1410` = 0x7AF078 (the 640 twins 0x4CF0 lower).
//!
//! - Volume panel (open `+0x424D`, button `+0x92` zone 0x7C): panel `+0x196` (121, 76) #33; the knobs `+0x19C`
//!   (131, 104 + pos) #44 (sound effects) and `+0x1A2` (164, 99 + pos) #45 (CD music), zones 0x85 / 0x86 from the
//!   knob sprite's box (0x62A670), positions `+0x4250` / `+0x4254` in 0..travel (`+0x12E` = 243; 640: 215);
//!   Mute SFX `+0xF4` (zone 0x7D, `+0x4260`), Mute CD `+0x102` (0x7E, `+0x4261`), Test SFX's `+0x110` (0x8B,
//!   `+0x4286`). A press on a knob starts its drag (`+0x4264`); while the button is held, `pos = mouse y − y0 −
//!   record y − 10` (clamped) wherever the mouse is, and 0x7049D0 sets both volumes `+0x4258` / `+0x425C` (prefs.rs
//!   `slider_volume`) on the mixer. Opening the panel places the knobs from the volumes (0x704990).
//! - CD player panel (open `+0x4265`, button `+0xA0` zone 0x7F): panel `+0x1A8` (152, 172) #46; Random / Continuous
//!   / Repeat Play `+0xAE` / `+0xBC` / `+0xCA` (zones 0x80..0x82, one of three; state 2 = off while both ambient
//!   switches are on), Ambient in City `+0xD8` (0x83) and in Gang Organizer `+0xE6` (0x84); the four track rows
//!   "Selection 1".."Selection 4" (text records `+0x3B0 + 0x14 k`, zones 0x87..0x8A = CD tracks 2..5, mode 1 for
//!   the selected track `+0x427C`). Every change goes through 0x704BA0 ([`cd_apply`]).
//!
//! The panels have no Stop / Play / Next / Previous buttons: music off is Mute CD (the track keeps playing
//! silently, as the original's muted CD line), a track is chosen by its row.

use super::pages::{OptPanel, PgBtn};
use super::*;
use crate::audio::MusicSettings;
use crate::org_rec::{self, Pair, SprRec, TextRec};
use crate::prefs;
use std::sync::OnceLock;

const SAVE: u8 = 22;
/// The Game Options page's record member (`+0x1410`) in the 800 set.
const OPTIONS: u32 = 0x7AF078;

/// What the panels ask of the sound device (main.rs takes them with [`Organiser::take_sound`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundCmd {
    /// Test SFX's on / off (0x7301E0 / 0x730CB0).
    Test(bool),
    /// `CD_next_track(1)` after a CD panel change (0x704BA0).
    RestartMusic,
}

/// The panels' own state in the organiser (`+0x4140` block).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct SndUi {
    /// The knob positions `+0x4250` / `+0x4254` in the pixels of the drawn set (800 or 640).
    pub knob: [i32; 2],
    /// The knob being dragged (`+0x4264` with zone 0x85 / 0x86).
    pub drag: Option<usize>,
    /// Test SFX's playing (`+0x4286`).
    pub test: bool,
    /// The CD panel's selected track `+0x427C` (synced from the player every update, 0x5EC440's tail).
    pub sel: u32,
    pub cmds: Vec<SoundCmd>,
}

struct Recs {
    knob: [Pair<SprRec>; 2],
    /// Slider travel (800, 640): `+0x12E`.
    travel: (i32, i32),
    tracks: [Pair<TextRec>; 4],
}

static RECS: OnceLock<Option<Recs>> = OnceLock::new();

/// The records read (organiser.rs `warm_up`).
pub(super) fn warm() {
    let _ = recs();
}

fn recs() -> Option<&'static Recs> {
    RECS.get_or_init(|| {
        let exe = org_art::exe()?;
        let spr = |off| org_rec::read(&exe, OPTIONS, off, SprRec::parse);
        let txt = |k: u32| org_rec::read(&exe, OPTIONS, 0x3B0 + 0x14 * k, TextRec::parse);
        let travel = |va: u32| org_art::pe_slice(&exe, va + 0x12E, 2).map(|b| i32::from(u16::from_le_bytes([b[0], b[1]])));
        Some(Recs {
            knob: [spr(0x19C)?, spr(0x1A2)?],
            travel: (travel(OPTIONS)?, travel(OPTIONS - org_art::SET_LEN)?),
            tracks: [txt(0)?, txt(1)?, txt(2)?, txt(3)?],
        })
    })
    .as_ref()
}

/// The slider travel of the drawn set (the record, else the known 243 / 215).
fn travel(small: bool) -> i32 {
    match (recs(), small) {
        (Some(r), false) => r.travel.0,
        (Some(r), true) => r.travel.1,
        (None, false) => prefs::TRAVEL_800,
        (None, true) => prefs::TRAVEL_640,
    }
}

/// `OrgOptions_cd_apply` 0x704BA0: the CD panel's states (`modes` = Random / Continuous / Repeat pressed, `amb` =
/// Ambient in City / in Organizer, `sel` = `+0x427C`) into the player's settings. With neither both ambient
/// switches on nor a mode, Continuous goes on. The original writes the seven registry values here (the caller
/// stores prefs). Returns whether to call `CD_next_track(1)`: Ambient in Organizer switched on or off, or (with it
/// off) another track chosen — then the player is set so that the next track is `sel` (repeat track = `sel`, or
/// current = `sel − 1`). Afterwards a chosen music track (2..5) becomes the repeat track.
pub fn cd_apply(m: &mut MusicSettings, modes: [bool; 3], amb: [bool; 2], sel: u32) -> bool {
    let (old_iface, old_track) = (m.interface_ambient, m.current_track);
    m.random_play = modes[0];
    m.cont_play = modes[1];
    m.repeat_play = modes[2];
    m.game_ambient = amb[0];
    m.interface_ambient = amb[1];
    m.current_track = sel;
    if !(amb[0] && amb[1]) && !modes.iter().any(|&b| b) {
        m.cont_play = true;
    }
    let restart = if m.interface_ambient {
        !old_iface
    } else if old_iface {
        true
    } else if old_track == sel {
        false
    } else {
        if m.repeat_play {
            m.repeat_track = sel;
        } else {
            m.current_track = sel.wrapping_sub(1);
        }
        true
    };
    if (2..=5).contains(&sel) {
        m.repeat_track = sel;
    }
    restart
}

/// The CD panel's button states from the player (0x704A50 / 0x704BA0): the three modes (state 2 while both ambient
/// switches are on) and the two ambient switches.
pub fn cd_states(m: &MusicSettings) -> ([u8; 3], [bool; 2]) {
    let modes = if m.game_ambient && m.interface_ambient { [2; 3] } else { [m.random_play, m.cont_play, m.repeat_play].map(u8::from) };
    (modes, [m.game_ambient, m.interface_ambient])
}

/// 0x5EC440's tail, every update: the selected track follows the player's current track, except with Ambient in
/// Organizer on (both ambient: 6; organiser only: kept).
pub fn cd_sync(m: &MusicSettings, sel: u32) -> u32 {
    match (m.interface_ambient, m.game_ambient) {
        (true, true) => 6,
        (true, false) => sel,
        _ => m.current_track,
    }
}

impl Organiser {
    /// GU48: the screen size picked on the page since the last call (the window loop changes the frame).
    pub fn take_screen(&mut self) -> Option<(i32, i32)> {
        self.opts.screen.take()
    }

    /// The sound requests of the panels since the last call (main.rs: the sound device; playscript: printed).
    pub fn take_sound(&mut self) -> Vec<SoundCmd> {
        std::mem::take(&mut self.opts.snd.cmds)
    }

    /// A panel button opens / closes (0x703A20 resets the panels: a playing test sound stops); opening the Volume
    /// panel places the knobs from the volumes (0x704990).
    pub(super) fn snd_panel(&mut self, open_volume: bool) {
        if std::mem::take(&mut self.opts.snd.test) {
            self.opts.snd.cmds.push(SoundCmd::Test(false));
        }
        self.opts.snd.drag = None;
        if open_volume {
            let (t, p) = (travel(self.small), prefs::get());
            self.opts.snd.knob = [prefs::slider_pos(p.sfx_volume, t), prefs::slider_pos(p.cd_volume, t)];
        }
    }

    /// The presses of the two panels (0x5EBCF0).
    pub(super) fn snd_click(&mut self, b: PgBtn) {
        let mut m = prefs::get().music;
        let (states, mut amb) = cd_states(&m);
        let mut modes = states.map(|s| s == 1);
        let mut sel = self.opts.snd.sel;
        match b {
            PgBtn::Knob(k) => self.opts.snd.drag = Some(k),
            PgBtn::Mute(0) => prefs::update(|p| p.sfx_mute = !p.sfx_mute),
            PgBtn::Mute(_) => prefs::update(|p| p.cd_mute = !p.cd_mute),
            PgBtn::TestSfx => {
                self.opts.snd.test = !self.opts.snd.test;
                self.opts.snd.cmds.push(SoundCmd::Test(self.opts.snd.test));
            }
            PgBtn::CdMode(i) => {
                modes = [false; 3];
                modes[i] = true;
            }
            PgBtn::CdAmbient(0) => amb[0] = !amb[0],
            PgBtn::CdAmbient(_) => {
                // 0x84: switching it off also selects track 6 (`+0x427C` = 6)
                if amb[1] {
                    amb[1] = false;
                    sel = 6;
                } else {
                    amb[1] = true;
                }
            }
            PgBtn::CdTrack(k) => {
                // 0x87..0x8A: Random Play gives way to Continuous Play; with both ambient switches on nothing else
                if modes[0] {
                    modes = [false, true, false];
                }
                if amb[0] && amb[1] {
                    return;
                }
                sel = k as u32 + 2;
            }
            _ => return,
        }
        if matches!(b, PgBtn::CdMode(_) | PgBtn::CdAmbient(_) | PgBtn::CdTrack(_)) {
            let restart = cd_apply(&mut m, modes, amb, sel);
            prefs::update(|p| p.music = m);
            self.opts.snd.sel = cd_sync(&m, sel);
            if restart {
                self.opts.snd.cmds.push(SoundCmd::RestartMusic);
            }
        }
    }

    /// The held mouse moves the dragged knob (0x5EC440, zones 0x85 / 0x86) and sets the volumes (0x7049D0).
    ///
    /// The knob follows the mouse's height wherever the mouse is, not only over the knob: while the left button is
    /// held, `Organiser_update` 0x5E4500 keeps the zone `+0x94` at the one pressed (`+0xD4`, the hit test's result
    /// is stored only with the button up), so 0x5EC440 sees zone 0x85 / 0x86 for the whole drag. The port asked for
    /// the knob under the mouse until the owner's play test (feedback 2026-12-18): the mouse is only 4 pixels below
    /// the music knob's top, so a quick upward move lost it.
    pub(super) fn snd_held(&mut self, _x: i32, y: i32) {
        let Some(k) = self.opts.snd.drag else { return };
        if self.opts.panel != OptPanel::Volume {
            return;
        }
        let Some(r) = recs() else { return };
        let (pos, t) = if self.small { (y - r.knob[k].r640.y - 10, travel(true)) } else { (y - self.oy - r.knob[k].r800.y - 10, travel(false)) };
        self.opts.snd.knob[k] = pos.clamp(0, t);
        let [a, b] = self.opts.snd.knob.map(|p| prefs::slider_volume(p, t));
        prefs::update(|p| {
            p.sfx_volume = a;
            if !org_art::game_dir().is_some_and(|g| g.is_independent()) {
                p.cd_volume = b;
            }
        });
    }

    /// The Volume panel (0x4780F0 with `+0x424D`).
    pub(super) fn snd_draw_volume(&mut self, f: &mut Frame, oa: &org_art::OrgArt, music: bool) {
        let (ox, oy) = (self.ox, self.oy);
        oa.draw(f, SAVE, 33, ox + 121, oy + 76);
        let p = prefs::get();
        if let Some(r) = recs() {
            let sliders = if music { 2 } else { 1 };
            for k in 0..sliders {
                let pos = self.opts.snd.knob[k];
                let mut rec = r.knob[k];
                // the position is in the drawn set's pixels
                if f.small {
                    rec.r640.y += pos;
                } else {
                    rec.r800.y += pos;
                }
                let bx = org_rec::draw_spr(f, oa, rec, 0, ox, oy);
                self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Pg(PgBtn::Knob(k))));
                // `OrgOptions_hit` 0x592450 tests the knob (0x62A670, no tooltip) before the page's buttons under it
                // (the Objectives button lies under the sound-effects knob): no tooltip on a knob
                org_rec::tip_block(bx);
            }
        }
        self.rec_btn(f, oa, SAVE, [60, 62, 62], 125, 393, usize::from(p.sfx_mute), Some(PgBtn::Mute(0)));
        // Both rails are printed on the card. Cover the unused socket with the crossed-out note, without a hit zone.
        if music {
            self.rec_btn(f, oa, SAVE, [61, 63, 63], 176, 393, usize::from(p.cd_mute), Some(PgBtn::Mute(1)));
        } else {
            oa.draw_keyed(f, SAVE, 63, 61, ox + 176, oy + 393, &oa.rgb);
        }
        self.rec_btn(f, oa, SAVE, [67, 68, 68], 129, 446, usize::from(self.opts.snd.test), Some(PgBtn::TestSfx));
    }

    /// The CD player panel (0x4780F0 with `+0x4265`).
    pub(super) fn snd_draw_cd(&mut self, f: &mut Frame, art: &Art, oa: &org_art::OrgArt) {
        let (ox, oy) = (self.ox, self.oy);
        let m = prefs::get().music;
        self.opts.snd.sel = cd_sync(&m, self.opts.snd.sel);
        let (modes, amb) = cd_states(&m);
        oa.draw(f, SAVE, 46, ox + 152, oy + 172);
        for (i, (sp, x)) in [([47u16, 48, 47], 188), ([49, 50, 49], 281), ([51, 52, 51], 376)].into_iter().enumerate() {
            self.rec_btn(f, oa, SAVE, sp, x, 311, usize::from(modes[i]), Some(PgBtn::CdMode(i)));
        }
        self.rec_btn(f, oa, SAVE, [53, 54, 53], 197, 176, usize::from(amb[0]), Some(PgBtn::CdAmbient(0)));
        self.rec_btn(f, oa, SAVE, [55, 56, 55], 349, 176, usize::from(amb[1]), Some(PgBtn::CdAmbient(1)));
        let Some(r) = recs() else { return };
        for (k, rec) in r.tracks.iter().enumerate() {
            let mode = usize::from(self.opts.snd.sel == k as u32 + 2);
            let set = if f.small { rec.r640 } else { rec.r800 };
            let prev = art.ink.replace(Some(oa.ink(set.ink[mode].0)));
            let (x, y) = rec.at(f, ox, oy);
            f.text(art, x, y, &format!("Selection {}", k + 1));
            art.ink.set(prev);
            // the row's zone (0x62A800): the record's box
            let bx = if f.small {
                let v = org_rec::virt_640;
                (v(set.x), v(set.y), v(set.x + set.w) - v(set.x), v(set.y + set.h) - v(set.y))
            } else {
                (ox + set.x, oy + set.y, set.w, set.h)
            };
            self.buttons.push((bx.0, bx.1, bx.2, bx.3, Btn::Pg(PgBtn::CdTrack(k))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> MusicSettings {
        MusicSettings::default()
    }

    /// 0x704BA0 on the cases the panel's buttons make.
    #[test]
    fn cd_apply_follows_the_original() {
        // Random Play on the playing track: no restart
        let mut s = m();
        assert!(!cd_apply(&mut s, [true, false, false], [false, false], 2));
        assert!(s.random_play && !s.cont_play && s.current_track == 2 && s.repeat_track == 2);
        // another track, sequential: current = sel - 1 so that CD_next_track(1) plays it
        let mut s = m();
        assert!(cd_apply(&mut s, [false, true, false], [false, false], 4));
        assert_eq!((s.current_track, s.repeat_track), (3, 4));
        let mut r = sim::rng::CrtRng::default();
        assert_eq!(crate::audio::next_track(&mut s, 1, &mut r), 4);
        // repeat mode: the repeat track
        let mut s = m();
        assert!(cd_apply(&mut s, [false, false, true], [false, false], 5));
        assert_eq!((s.current_track, s.repeat_track), (5, 5));
        assert_eq!(crate::audio::next_track(&mut s, 1, &mut r), 5);
        // no mode at all: Continuous goes on
        let mut s = m();
        s.cont_play = false;
        cd_apply(&mut s, [false; 3], [true, false], 2);
        assert!(s.cont_play && s.game_ambient);
        // both ambient switches: no mode forced
        let mut s = m();
        cd_apply(&mut s, [false; 3], [true, true], 2);
        assert!(!s.cont_play);
        // Ambient in Organizer on: restart (-> track 6); off again (sel 6): restart, sequential wraps to 2
        let mut s = m();
        assert!(cd_apply(&mut s, [false, true, false], [false, true], 3));
        assert_eq!(crate::audio::next_track(&mut s, 1, &mut r), 6);
        assert!(!cd_apply(&mut s, [false, true, false], [true, true], 6));
        assert!(cd_apply(&mut s, [false, true, false], [true, false], 6));
        assert_eq!(s.repeat_track, 3);
        assert_eq!(crate::audio::next_track(&mut s, 1, &mut r), 2);
    }

    fn setup() -> Option<(Art, Session)> {
        let g = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        if !g.has_executable() {
            return None;
        }
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        // the Options page does not depend on the game: any kept save will do
        let save = ["Week 25.011", "Week 11.011"].into_iter().find(|n| crate::testdata::has(&g, n)).unwrap_or("Week 25.011");
        Some((Art::load(&g).ok()?, crate::testdata::session(&g, save)?))
    }

    fn at(o: &Organiser, b: PgBtn) -> Option<(i32, i32)> {
        let small = o.small;
        o.buttons.iter().find(|x| x.4 == Btn::Pg(b)).map(|&(x, y, w, h, _)| {
            let (cx, cy) = (x + w / 2, y + h / 2);
            if small {
                ((cx * 4).div_euclid(5), (cy * 4).div_euclid(5))
            } else {
                (cx, cy)
            }
        })
    }

    #[test]
    #[ignore = "run alone with OPENGOC_TEST_FULL_SOUND_PACK set to an independent pack"]
    fn independent_sound_options() {
        let pack = std::path::PathBuf::from(std::env::var_os("OPENGOC_TEST_FULL_SOUND_PACK").unwrap());
        let g = formats::GameDir::without_executable(pack.join("absent")).with_pack(&pack, true).with_independent(vec![]);
        assert!(!pack.join("Music").exists());
        formats::read_trace::enable();
        g.check_independent().unwrap();
        org_art::init(&g);
        crate::portrait::init(&g);
        crate::names::init(&g);
        let art = Art::load(&g).unwrap();
        let mut s = Session::new_game(&g, "Harbour.dat").unwrap();
        let mut audio = crate::audio::Audio::open_recording(&g).unwrap();
        audio.start_music();
        audio.update(1);
        assert!(s.hit_the_streets());
        audio.update(0);
        assert!((0..100_000).any(|_| {
            audio.update(0);
            s.tick()
        }), "week did not finish");
        s.close_week_box();
        audio.update(1);
        for (w, h) in [(800, 600), (640, 480)] {
            let mut o = Organiser::new();
            o.page = Page::Options;
            let mut f = Frame::new(w, h);
            o.draw(&mut f, &art, &s);
            let (x, y) = at(&o, PgBtn::OptPanel(OptPanel::Volume)).unwrap();
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
            o.draw(&mut f, &art, &s);
            assert!(at(&o, PgBtn::Mute(0)).is_some());
            let cd = prefs::get().cd_volume;
            let (x, y) = at(&o, PgBtn::Knob(0)).unwrap();
            o.click(&mut s, x, y);
            o.held(x, y + 50);
            o.release(&mut s, x, y + 50);
            assert_eq!(prefs::get().cd_volume, cd);
            let (x, y) = at(&o, PgBtn::TestSfx).unwrap();
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
            assert_eq!(o.take_sound(), [SoundCmd::Test(true)]);
            for b in [PgBtn::Knob(1), PgBtn::Mute(1), PgBtn::OptPanel(OptPanel::Cd)] {
                assert!(at(&o, b).is_none(), "{b:?}");
            }
        }
        assert!(formats::read_trace::lines().is_empty(), "{}", formats::read_trace::report());
    }

    /// The panels through the organiser at 800 and 640: a knob drag sets the volume of 0x7049D0 for the set's travel
    /// (and the other one from its knob), a mouse off the knob still moves it, the mutes toggle, a track row asks for
    /// `CD_next_track(1)` and the player is set so that it plays that track. The only test that changes the
    /// process-wide settings (prefs.rs); it puts the defaults back.
    #[test]
    fn panels_drive_the_settings() {
        let Some((art, mut s)) = setup() else { return };
        prefs::set(prefs::Prefs::default());
        for (w, h, travel) in [(800, 600, prefs::TRAVEL_800), (640, 480, prefs::TRAVEL_640)] {
            prefs::set(prefs::Prefs::default());
            let mut o = Organiser::new();
            o.page = Page::Options;
            let mut f = Frame::new(w, h);
            o.draw(&mut f, &art, &s);
            let (x, y) = at(&o, PgBtn::OptPanel(OptPanel::Volume)).unwrap();
            o.click(&mut s, x, y);
            o.release(&mut s, x, y);
            o.draw(&mut f, &art, &s);
            // the knobs placed from 200 / 100 (0x704990)
            assert_eq!(o.opts.snd.knob, [prefs::slider_pos(200, travel), prefs::slider_pos(100, travel)]);
            let (kx, ky) = at(&o, PgBtn::Knob(0)).unwrap();
            o.click(&mut s, kx, ky);
            assert_eq!(o.opts.snd.drag, Some(0));
            let mut y = ky;
            for _ in 0..40 {
                y += 2;
                o.held(kx, y);
                o.draw(&mut f, &art, &s);
            }
            let pos = o.opts.snd.knob[0];
            assert!(pos > prefs::slider_pos(200, travel), "the knob moved down");
            let p = prefs::get();
            assert_eq!(p.sfx_volume, prefs::slider_volume(pos, travel));
            assert_eq!(p.cd_volume, prefs::slider_volume(prefs::slider_pos(100, travel), travel));
            assert!(p.sfx_volume < 200);
            // off the knob (0x5E4500 keeps the pressed zone while the button is held): a fast move up in one frame
            // still takes the knob along, to the top
            o.held(kx + 300, ky - 400);
            assert_eq!(o.opts.snd.knob[0], 0);
            assert_eq!(prefs::get().sfx_volume, 255);
            o.held(kx + 300, y);
            assert_eq!(o.opts.snd.knob[0], pos);
            o.release(&mut s, kx + 300, y);
            assert_eq!(o.opts.snd.drag, None);
            // after the release the held mouse moves nothing
            o.held(kx, ky);
            assert_eq!(o.opts.snd.knob[0], pos);
            for b in [PgBtn::Mute(0), PgBtn::Mute(1), PgBtn::TestSfx] {
                let (x, y) = at(&o, b).unwrap();
                o.click(&mut s, x, y);
                o.release(&mut s, x, y);
                o.draw(&mut f, &art, &s);
            }
            let p = prefs::get();
            assert!(p.sfx_mute && p.cd_mute && p.sfx_gain() == 0.0 && p.music_level() == 0);
            assert_eq!(o.take_sound(), [SoundCmd::Test(true)]);
            // the CD panel: switching panels stops the test sound (0x703A20); "Selection 3" = track 4
            let (x, y) = at(&o, PgBtn::OptPanel(OptPanel::Cd)).unwrap();
            o.click(&mut s, x, y);
            o.draw(&mut f, &art, &s);
            assert_eq!(o.take_sound(), [SoundCmd::Test(false)]);
            let (x, y) = at(&o, PgBtn::CdTrack(2)).unwrap();
            o.click(&mut s, x, y);
            assert_eq!(o.take_sound(), [SoundCmd::RestartMusic]);
            let mut m = prefs::get().music;
            assert_eq!(crate::audio::next_track(&mut m, 1, &mut sim::rng::CrtRng::default()), 4);
            // both ambient switches: the mode buttons have no zone
            for b in [PgBtn::CdAmbient(0), PgBtn::CdAmbient(1)] {
                o.draw(&mut f, &art, &s);
                let (x, y) = at(&o, b).unwrap();
                o.click(&mut s, x, y);
            }
            o.draw(&mut f, &art, &s);
            assert!(at(&o, PgBtn::CdMode(1)).is_none());
            assert!(prefs::get().music.game_ambient && prefs::get().music.interface_ambient);
        }
        prefs::set(prefs::Prefs::default());
    }

    #[test]
    fn cd_states_and_sync() {
        let mut s = m();
        assert_eq!(cd_states(&s), ([0, 1, 0], [false, false]));
        assert_eq!(cd_sync(&s, 5), 2);
        s.interface_ambient = true;
        assert_eq!(cd_sync(&s, 5), 5);
        s.game_ambient = true;
        assert_eq!(cd_states(&s), ([2, 2, 2], [true, true]));
        assert_eq!(cd_sync(&s, 5), 6);
    }
}
