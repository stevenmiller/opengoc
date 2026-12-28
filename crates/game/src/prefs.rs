// SPDX-License-Identifier: GPL-3.0-or-later
//! Settings kept between runs (docs/systems/audio.md §8): the Game Options page's Volume and CD player panels
//! (organiser/soundopts.rs) and the main menu's Advanced Options (mainmenu.rs).
//!
//! The original keeps them as `REG_DWORD` values in its own registry location; this port never reads that location.
//! - `MIXER_SFX_VOLUME`, `MIXER_CD_VOLUME`, `MIXER_SFX_MUTE`, `MIXER_CD_MUTE`: read at start-up by 0x4BB6C0 (missing
//!   `MIXER_SFX_VOLUME`: all four written as 200, 100, 0, 0) and put on the **Windows mixer** (wave-out line
//!   0x1008 volume 0x4BB020 / mute 0x4BB310 (with the synthesizer line 0x1004), CD line 0x1005 volume 0x4BAEB0 /
//!   mute 0x4BB190: value · 0x101 on every channel, mute as the control's bool); written back from the mixer by
//!   0x4BB7A0 when the game loses the focus (0x72DD90), which also gives Windows its own mixer settings back
//!   (0x4BB600 / 0x4BB690; on activation 0x4BB660 / 0x4BB630 swap again).
//! - `RandomPlay` .. `RepeatTrack`: the CD player (0x514D40 reads, the CD panel's 0x704BA0 writes on every change).
//! - `DEFAULT_GENDER`, `DEFAULT_ETHNICGROUP`, `DEFAULT_HEAD`, `DEFAULT_HAIR`, `DEFAULT_EYES`, `DEFAULT_NOSE`,
//!   `DEFAULT_MOUTH` (`REG_DWORD`) and `DEFAULT_FIRSTNAME`, `DEFAULT_SECONDNAME`, `DEFAULT_NICKNAME` (`REG_SZ`, the
//!   string without its NUL, 0x69E8E0; read into 14-byte buffers by 0x69EAA0): the gang leader of the New Game
//!   page (run 35 N, [`LeaderPrefs`]). The original keeps the leader **only** there: the portrait code 0x63A7F0 reads
//!   the seven numbers again on every draw (0x63A550; a missing `DEFAULT_GENDER` makes it write a random face
//!   with the C rand(), but `Registry_write_defaults` 0x5949C0 has written 0s on the first run), `FE_page_new_game`
//!   0x636C60 reads the names (missing `DEFAULT_FIRSTNAME`: writes the install's default names), and the Change
//!   Details page writes each change at once: the sex button `DEFAULT_GENDER` + `DEFAULT_HEAD` (that sex's last
//!   face), the face arrows `DEFAULT_HEAD`, the look arrows hair / eyes / nose / mouth (0x6475D0), the name edits on
//!   every change (EN_CHANGE), the colour buttons `DEFAULT_COLOUR`; Cancel writes the saved copy back (0x647710).
//!   The port reads them once at start-up into the menu's leader and writes the leader whenever it changed.
//! - `SP_SOUND`, `SP_CD`, `SP_VSYNC`, `SP_MMX`, `SP_MOUSE`: Advanced Options (0x648950 reads, defaults 1 1 1 1 0;
//!   the menu writes each toggle at once and all five on Cancel); App_init 0x729EF0 reads `SP_SOUND` (sound
//!   manager on / off) and `SP_CD` (the CD player's `+0x40`) at program start.
//!
//! OpenGOC stores these values under `HKEY_CURRENT_USER\\Software\\OpenGOC` and never touches the Windows mixer:
//! volumes scale the game's own output ([`Prefs::sfx_gain`], [`Prefs::music_level`]). A one-time compatibility
//! import from an older per-user key is available only when `OPENGOC_IMPORT_PREFS_KEY` is explicitly set; it is
//! never written to. Nothing is read or written unless the window loop calls [`enable_store`] (tests and headless
//! runs use the defaults).

use crate::audio::MusicSettings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// OpenGOC's registry key used under the current-user hive. Original-game preferences are never read.
pub const KEY: &str = "SOFTWARE\\OpenGOC";

/// The Volume panel's slider travel at 800×600 (record `+0x1410 +0x12E` of 0x7AF078 = 243; the 640 set 215).
pub const TRAVEL_800: i32 = 243;
pub const TRAVEL_640: i32 = 215;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefs {
    /// `MIXER_SFX_VOLUME` 0..255 (default 200): the original's wave-out line, i.e. every DirectSound sound (effects,
    /// speech, interface sounds, narration, the test sound).
    pub sfx_volume: u8,
    /// `MIXER_CD_VOLUME` 0..255 (default 100): the original's CD-audio line (the music).
    pub cd_volume: u8,
    /// `MIXER_SFX_MUTE` / `MIXER_CD_MUTE` (default 0).
    pub sfx_mute: bool,
    pub cd_mute: bool,
    /// The CD player's settings (`RandomPlay` .. `RepeatTrack`).
    pub music: MusicSettings,
    /// Advanced Options `SP_SOUND`, `SP_CD`, `SP_VSYNC`, `SP_MMX`, `SP_MOUSE` (mainmenu.rs `advanced`).
    pub advanced: [bool; 5],
    /// Run 35 J: the front end's game set-up (`DEFAULT_GAMETYPE` .. `DEFAULT_TERRITORY`, read by `Setup_describe`
    /// 0x63AC90, which writes its defaults when `DEFAULT_GAMETYPE` is missing; the menu's controls write theirs at
    /// once, 0x63C090) and the leader's gang colour (`DEFAULT_COLOUR`).
    pub setup: crate::setup::Setup,
    pub colour: u8,
    /// Run 35 N: the gang leader (`DEFAULT_GENDER` .. `DEFAULT_NICKNAME`).
    pub leader: LeaderPrefs,
}

/// The leader's registry values: the seven face numbers as 0x63A550 packs them (gender `+0x9FC & 0x7F`, ethnic
/// group `+0x9FD`, head / hair / eyes / nose / mouth into `+0xA08` bits 0-5 / 6-7 / 8-10 / 11 / 12-14) and the
/// three names (14-byte buffers `+0xA1D` / `+0xA2B` / `+0xA39`, NUL-padded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeaderPrefs {
    pub gender: u32,
    pub ethnic: u32,
    pub head: u32,
    pub hair: u32,
    pub eyes: u32,
    pub nose: u32,
    pub mouth: u32,
    pub first: [u8; 14],
    pub second: [u8; 14],
    pub nick: [u8; 14],
}

/// A name as the 14-byte buffer (13 characters and the NUL, as `GetWindowTextA(.., 0xE)` / 0x69EAA0 keep it).
pub fn name14(s: &str) -> [u8; 14] {
    let mut b = [0u8; 14];
    for (d, c) in b.iter_mut().take(13).zip(s.bytes()) {
        *d = c;
    }
    b
}

/// The text of a 14-byte name buffer.
pub fn name_str(b: &[u8; 14]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(14);
    b[..n].iter().map(|&c| char::from(c)).collect()
}

impl Default for LeaderPrefs {
    /// `Registry_write_defaults` 0x5949C0 (first run): every face number 0; the install's default leader.
    fn default() -> Self {
        LeaderPrefs {
            gender: 0,
            ethnic: 0,
            head: 0,
            hair: 0,
            eyes: 0,
            nose: 0,
            mouth: 0,
            first: name14(&formats::tables::exe::ExeTexts::install().leader_first),
            second: name14(&formats::tables::exe::ExeTexts::install().leader_second),
            nick: name14(&formats::tables::exe::ExeTexts::install().leader_nick),
        }
    }
}

/// The leader's DWORD names in 0x63A550's read order.
pub const LEADER_DWORDS: [&str; 7] =
    ["DEFAULT_GENDER", "DEFAULT_ETHNICGROUP", "DEFAULT_HEAD", "DEFAULT_HAIR", "DEFAULT_EYES", "DEFAULT_NOSE", "DEFAULT_MOUTH"];
/// The leader's string names (first name, surname, nickname).
pub const LEADER_STRINGS: [&str; 3] = ["DEFAULT_FIRSTNAME", "DEFAULT_SECONDNAME", "DEFAULT_NICKNAME"];

impl LeaderPrefs {
    fn dwords(&self) -> [u32; 7] {
        [self.gender, self.ethnic, self.head, self.hair, self.eyes, self.nose, self.mouth]
    }

    /// The menu's leader from these values (as 0x63A550 / 0x63A7F0 / 0x636C60 load them): the sex from the low 7
    /// bits of the gender, the face bits from the five parts (each masked to its field), the last face of that sex
    /// (`+0xA48` / `+0xA4C`) = the head; the other sex's last face, the look counters and the colour are `base`'s.
    pub fn apply(&self, base: &crate::setup::Leader) -> crate::setup::Leader {
        let mut l = base.clone();
        l.female = self.gender & 0x7F != 0;
        l.name_group = self.ethnic as u8;
        l.face_bits = (self.head & 0x3F) | (self.hair & 3) << 6 | (self.eyes & 7) << 8 | (self.nose & 1) << 11 | (self.mouth & 7) << 12;
        if l.female {
            l.female_face = self.head & 0x3F;
        } else {
            l.male_face = self.head & 0x3F;
        }
        l.first = name_str(&self.first);
        l.last = name_str(&self.second);
        l.nick = name_str(&self.nick);
        l
    }

    /// The values of the menu's leader (what its writes leave in the registry).
    pub fn of(l: &crate::setup::Leader) -> LeaderPrefs {
        let f = l.face_bits;
        LeaderPrefs {
            gender: u32::from(l.female),
            ethnic: u32::from(l.name_group),
            head: f & 0x3F,
            hair: (f >> 6) & 3,
            eyes: (f >> 8) & 7,
            nose: (f >> 11) & 1,
            mouth: (f >> 12) & 7,
            first: name14(&l.first),
            second: name14(&l.last),
            nick: name14(&l.nick),
        }
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            sfx_volume: 200,
            cd_volume: 100,
            sfx_mute: false,
            cd_mute: false,
            music: MusicSettings::default(),
            advanced: [true, true, true, true, false],
            setup: crate::setup::Setup::default(),
            colour: 0,
            leader: LeaderPrefs::default(),
        }
    }
}

/// The Advanced Options value names in the menu's order.
pub const ADVANCED: [&str; 5] = ["SP_SOUND", "SP_CD", "SP_VSYNC", "SP_MMX", "SP_MOUSE"];

/// A slider position (pixels below the top, 0..=travel) → volume (`OrgOptions_set_volumes` 0x7049D0:
/// `min(255, (travel − pos) · 256 / travel)`).
pub fn slider_volume(pos: i32, travel: i32) -> u8 {
    let pos = pos.clamp(0, travel);
    ((travel - pos) * 256 / travel.max(1)).min(255) as u8
}

/// A volume → slider position (`OrgOptions_volume_knobs` 0x704990: `travel − (volume · travel >> 8)`), when the
/// panel opens.
pub fn slider_pos(volume: u8, travel: i32) -> i32 {
    travel - ((i32::from(volume) * travel) >> 8)
}

/// A mixer volume 0..255 → linear gain 0..1 for the port's own output. The original sets the Windows mixer line to
/// `volume · 0x101`, whose loudness curve is the driver's; the port uses a square law (an audio taper: half way
/// = −12 dB, 200 = −4.2 dB, 100 = −16.3 dB, 0 = silent) so the whole slider is useful. Decided (run 50 f5): the
/// original's curve is not the game's but the mixer driver's (Windows 9x drivers mostly linear in amplitude, the
/// Vista+ legacy-mixer mapping an audio taper of their own), so there is no one curve to match.
pub fn gain(volume: u8) -> f32 {
    let g = f32::from(volume) / 255.0;
    g * g
}

impl Prefs {
    /// The game's mixer gain: every sound effect, speech and interface sound (0 when muted).
    pub fn sfx_gain(&self) -> f32 {
        if self.sfx_mute {
            0.0
        } else {
            gain(self.sfx_volume)
        }
    }

    /// The music's MCI volume 0..1000 (`setaudio … volume`, linear amplitude: 1000 = as recorded; 0 when muted).
    pub fn music_level(&self) -> u32 {
        if self.cd_mute {
            0
        } else {
            (gain(self.cd_volume) * 1000.0).round() as u32
        }
    }

    /// The values as the registry holds them (name, DWORD).
    pub fn values(&self) -> Vec<(&'static str, u32)> {
        let m = &self.music;
        let mut v = vec![
            ("MIXER_SFX_VOLUME", u32::from(self.sfx_volume)),
            ("MIXER_CD_VOLUME", u32::from(self.cd_volume)),
            ("MIXER_SFX_MUTE", u32::from(self.sfx_mute)),
            ("MIXER_CD_MUTE", u32::from(self.cd_mute)),
            ("RandomPlay", u32::from(m.random_play)),
            ("ContPlay", u32::from(m.cont_play)),
            ("RepeatPlay", u32::from(m.repeat_play)),
            ("GameAmbient", u32::from(m.game_ambient)),
            ("InterfaceAmbient", u32::from(m.interface_ambient)),
            ("CurrentTrack", m.current_track),
            ("RepeatTrack", m.repeat_track),
        ];
        v.extend(ADVANCED.iter().zip(self.advanced).map(|(n, on)| (*n, u32::from(on))));
        let st = &self.setup;
        v.extend([
            ("DEFAULT_GAMETYPE", u32::from(st.objective)),
            ("DEFAULT_SGPOWER", st.power as u32),
            ("DEFAULT_SGWEALTH", st.wealth as u32),
            ("DEFAULT_SGTERRITORY", st.territory as u32),
            ("DEFAULT_SCREENRES", st.res as u32),
            ("DEFAULT_ECONOMY", u32::from(st.economy)),
            ("DEFAULT_OPPONENTS", u32::from(st.opponents)),
            ("DEFAULT_MONEY", st.money as u32),
            ("DEFAULT_HOODS", st.hoods as u32),
            ("DEFAULT_TERRITORY", st.businesses as u32),
            ("DEFAULT_COLOUR", u32::from(self.colour)),
        ]);
        v.extend(LEADER_DWORDS.iter().zip(self.leader.dwords()).map(|(n, x)| (*n, x)));
        v.push(("DETECTIVES", st.rules.detectives as u32));
        v.push(("AI_EXPANSION", st.rules.expansion as u32));
        v.push(("WITNESSES", st.rules.witnesses as u32));
        v.push(("TOP_HOODS", st.rules.top_hoods as u32));
        v.push(("BUSINESSMEN", st.rules.businessmen as u32));
        v.push(("SKILL_LABELS", st.rules.g1 as u32));
        v.push(("RIVAL_RAIDS", st.rules.ga16 as u32));
        v.push(("COLLECTION_REACH", st.rules.collection as u32));
        v.push(("EVALUATE_BLOCK", st.rules.evaluate_block as u32));
        v.push(("CIVIC_DONATIONS", st.rules.civic_donations as u32));
        v.push(("RIVAL_DONATIONS", st.rules.rival_donations as u32));
        v.push(("RIVAL_BRIBES", st.rules.rival_bribes as u32));
        v.push(("RIVAL_CARS", st.rules.rival_cars as u32));
        v.push(("NO_SQUEALER_TIPS", st.rules.no_tips as u32));
        v
    }

    /// The string values (the leader's names; `REG_SZ`).
    pub fn strings(&self) -> Vec<(&'static str, String)> {
        let l = &self.leader;
        LEADER_STRINGS.iter().zip([&l.first, &l.second, &l.nick]).map(|(n, b)| (*n, name_str(b))).collect()
    }

    /// The names from stored strings (`get(name)`); a missing one keeps its default (the original writes the
    /// install's default names when the first name is missing, 0x636C60).
    pub fn with_strings(mut self, get: impl Fn(&str) -> Option<String>) -> Prefs {
        let l = &mut self.leader;
        for (n, b) in LEADER_STRINGS.iter().zip([&mut l.first, &mut l.second, &mut l.nick]) {
            if let Some(s) = get(n) {
                *b = name14(&s);
            }
        }
        self
    }

    /// From stored values (`get(name)`); a missing value keeps its default. The volumes are the low byte (the
    /// original passes the DWORD to the byte setters 0x4BB020 / 0x4BAEB0), a flag any non-zero byte; a current
    /// track outside the CD's 2..7 is 2 (the port's guard: the original would ask MCI for it).
    pub fn from_values(get: impl Fn(&str) -> Option<u32>) -> Prefs {
        let d = Prefs::default();
        let byte = |n: &str, d: u8| get(n).map_or(d, |v| v as u8);
        let flag = |n: &str, d: bool| get(n).map_or(d, |v| v as u8 != 0);
        let dm = d.music;
        let music = MusicSettings {
            random_play: flag("RandomPlay", dm.random_play),
            cont_play: flag("ContPlay", dm.cont_play),
            repeat_play: flag("RepeatPlay", dm.repeat_play),
            game_ambient: flag("GameAmbient", dm.game_ambient),
            interface_ambient: flag("InterfaceAmbient", dm.interface_ambient),
            current_track: get("CurrentTrack").filter(|t| (2..=7).contains(t)).unwrap_or(dm.current_track),
            repeat_track: get("RepeatTrack").unwrap_or(dm.repeat_track),
        };
        let mut advanced = d.advanced;
        for (k, n) in ADVANCED.iter().enumerate() {
            advanced[k] = flag(n, advanced[k]);
        }
        // the set-up as 0x63AC90 reads it (bytes for the game type, economy, opponents); values the menu cannot
        // show are kept at their defaults (the port's guard)
        let ds = d.setup;
        let int = |n: &str, d: i32, lo: i32, hi: i32| get(n).map(|v| v as i32).filter(|v| (lo..=hi).contains(v)).unwrap_or(d);
        let small = |n: &str, d: u8, hi: u8| get(n).map(|v| v as u8).filter(|&v| v <= hi).unwrap_or(d);
        let switches = crate::fixes::rule_switches();
        let setup = crate::setup::Setup {
            objective: small("DEFAULT_GAMETYPE", ds.objective, 3),
            power: int("DEFAULT_SGPOWER", ds.power, 20, 100),
            wealth: int("DEFAULT_SGWEALTH", ds.wealth, 100_000, 500_000),
            territory: int("DEFAULT_SGTERRITORY", ds.territory, 100, 500),
            res: get("DEFAULT_SCREENRES").map(|v| v as i32).filter(|v| [640, 800, 1024].contains(v)).unwrap_or(ds.res),
            economy: small("DEFAULT_ECONOMY", ds.economy, 2),
            opponents: small("DEFAULT_OPPONENTS", ds.opponents, 3),
            money: int("DEFAULT_MONEY", ds.money, 3000, 10_000),
            hoods: int("DEFAULT_HOODS", ds.hoods, 6, 10),
            businesses: int("DEFAULT_TERRITORY", ds.businesses, 1, 10),
            rules: sim::city_rules::CityRules {
                evaluate_block: small("EVALUATE_BLOCK", 0, 1) == 1,
                civic_donations: small("CIVIC_DONATIONS", 0, 1) == 1,
                rival_donations: small("RIVAL_DONATIONS", 0, 1) == 1,
                rival_bribes: small("RIVAL_BRIBES", 0, 1) == 1,
                rival_cars: small("RIVAL_CARS", 0, 1) == 1,
                no_tips: small("NO_SQUEALER_TIPS", 0, 1) == 1,
                g1: flag("SKILL_LABELS", switches.legacy_g1),
                ga16: flag("RIVAL_RAIDS", switches.legacy_ga16),
                ..sim::city_rules::CityRules::from_all_codes(small("DETECTIVES", 0, 2), small("AI_EXPANSION", 0, 2), small("WITNESSES", 0, 2))
                    .with_hood_mix(small("TOP_HOODS", 0, 2), small("BUSINESSMEN", 0, 2))
                    .with_collection(small("COLLECTION_REACH", 0, 2))
            },
        };
        let dl = d.leader;
        let dw = |n: &str, d: u32| get(n).unwrap_or(d);
        let leader = LeaderPrefs {
            gender: dw("DEFAULT_GENDER", dl.gender),
            ethnic: dw("DEFAULT_ETHNICGROUP", dl.ethnic),
            head: dw("DEFAULT_HEAD", dl.head),
            hair: dw("DEFAULT_HAIR", dl.hair),
            eyes: dw("DEFAULT_EYES", dl.eyes),
            nose: dw("DEFAULT_NOSE", dl.nose),
            mouth: dw("DEFAULT_MOUTH", dl.mouth),
            ..dl
        };
        Prefs {
            setup,
            leader,
            colour: small("DEFAULT_COLOUR", d.colour, 3),
            sfx_volume: byte("MIXER_SFX_VOLUME", d.sfx_volume),
            cd_volume: byte("MIXER_CD_VOLUME", d.cd_volume),
            sfx_mute: flag("MIXER_SFX_MUTE", d.sfx_mute),
            cd_mute: flag("MIXER_CD_MUTE", d.cd_mute),
            music,
            advanced,
        }
    }
}

static CURRENT: Mutex<Option<Prefs>> = Mutex::new(None);
static SAVED: Mutex<Option<Prefs>> = Mutex::new(None);
static STORE: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The settings now (the defaults until [`enable_store`] loaded the stored ones).
pub fn get() -> Prefs {
    lock(&CURRENT).unwrap_or_default()
}

/// Changes the settings (stored by the next [`save`]).
pub fn set(p: Prefs) {
    *lock(&CURRENT) = Some(p);
}

/// Changes the settings with `f`.
pub fn update(f: impl FnOnce(&mut Prefs)) {
    let mut g = lock(&CURRENT);
    let mut p = g.unwrap_or_default();
    f(&mut p);
    *g = Some(p);
}

/// The window loops (menu and game) call this once: from now on the settings come from and go to the registry.
/// The first call loads them.
pub fn enable_store() {
    if STORE.swap(true, Ordering::SeqCst) {
        return;
    }
    // Optional one-time compatibility import: the caller supplies the old per-user key explicitly.
    // The source key is read-only; all writes continue to use OpenGOC's own key.
    let import_key = std::env::var("OPENGOC_IMPORT_PREFS_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty() && key != KEY);
    let read_dword = |name: &str| {
        platform::registry::read_dword(KEY, name)
            .or_else(|| import_key.as_deref().and_then(|key| platform::registry::read_dword(key, name)))
    };
    let read_string = |name: &str| {
        platform::registry::read_string(KEY, name, 14)
            .or_else(|| import_key.as_deref().and_then(|key| platform::registry::read_string(key, name, 14)))
    };
    let p = Prefs::from_values(read_dword).with_strings(read_string);
    *lock(&SAVED) = Some(p);
    set(p);
}

/// Writes the settings when they changed since the last write (only after [`enable_store`]); true if written.
pub fn save() -> bool {
    if !STORE.load(Ordering::SeqCst) {
        return false;
    }
    let p = get();
    let mut saved = lock(&SAVED);
    if *saved == Some(p) {
        return false;
    }
    let strings = p.strings();
    let named: Vec<(&str, &str)> = strings.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let ok = platform::registry::write_dwords(KEY, &p.values()) & platform::registry::write_strings(KEY, &named);
    if ok {
        *saved = Some(p);
    } else {
        if cfg!(windows) {
            eprintln!("settings: could not write HKEY_CURRENT_USER\\{KEY}");
        } else {
            eprintln!("settings: could not write user settings");
        }
        *saved = Some(p); // do not retry every frame
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0x7049D0 / 0x704990 at both record sets: ends, rounding, and the open → drag round trip.
    #[test]
    fn slider_mapping_matches_the_original() {
        for t in [TRAVEL_800, TRAVEL_640] {
            assert_eq!(slider_volume(0, t), 255); // 256 clamped to 255
            assert_eq!(slider_volume(t, t), 0);
            assert_eq!(slider_volume(-5, t), 255);
            assert_eq!(slider_volume(t + 9, t), 0);
            assert_eq!(slider_pos(0, t), t);
            assert_eq!(slider_pos(255, t), t - ((255 * t) >> 8));
        }
        // the defaults at 800: 200 -> knob 54 px down -> 199 (the original loses one step on each open / drag)
        assert_eq!(slider_pos(200, TRAVEL_800), 54);
        assert_eq!(slider_volume(54, TRAVEL_800), 199);
        assert_eq!(slider_pos(100, TRAVEL_800), 149);
        assert_eq!(slider_volume(149, TRAVEL_800), 99);
        assert_eq!(slider_volume(121, TRAVEL_800), 128);
        assert_eq!(slider_volume(107, TRAVEL_640), 128);
        // monotonic: lower knob = quieter
        for t in [TRAVEL_800, TRAVEL_640] {
            assert!((0..t).all(|p| slider_volume(p, t) >= slider_volume(p + 1, t)));
        }
    }

    #[test]
    fn volume_to_gain_and_mci_level() {
        assert_eq!(gain(0), 0.0);
        assert_eq!(gain(255), 1.0);
        assert!((gain(128) - 0.252).abs() < 1e-3);
        let mut p = Prefs::default();
        assert!((p.sfx_gain() - 0.615).abs() < 1e-3);
        assert_eq!(p.music_level(), 154);
        p.cd_volume = 255;
        assert_eq!(p.music_level(), 1000);
        p.cd_mute = true;
        p.sfx_mute = true;
        assert_eq!((p.music_level(), p.sfx_gain()), (0, 0.0));
        assert!((0..255u8).all(|v| gain(v) < gain(v + 1)));
    }

    #[test]
    fn registry_values_round_trip_with_defaults() {
        let d = Prefs::default();
        assert_eq!(Prefs::from_values(|_| None), d);
        let v = d.values();
        assert_eq!(v.len(), 48);
        // the Game Rules page's choices (Standard: codes 0)
        assert_eq!(&v[34..], &[("DETECTIVES", 0), ("AI_EXPANSION", 0), ("WITNESSES", 0), ("TOP_HOODS", 0), ("BUSINESSMEN", 0), ("SKILL_LABELS", 0), ("RIVAL_RAIDS", 0), ("COLLECTION_REACH", 0), ("EVALUATE_BLOCK", 0), ("CIVIC_DONATIONS", 0), ("RIVAL_DONATIONS", 0), ("RIVAL_BRIBES", 0), ("RIVAL_CARS", 0), ("NO_SQUEALER_TIPS", 0)]);
        assert_eq!(&v[..4], &[("MIXER_SFX_VOLUME", 200), ("MIXER_CD_VOLUME", 100), ("MIXER_SFX_MUTE", 0), ("MIXER_CD_MUTE", 0)]);
        assert_eq!(v[9], ("CurrentTrack", 2));
        assert_eq!(&v[11..16], &[("SP_SOUND", 1), ("SP_CD", 1), ("SP_VSYNC", 1), ("SP_MMX", 1), ("SP_MOUSE", 0)]);
        // run 35 J: 0x63AC90's defaults in its write order (game type, power, wealth, territory, screen, economy,
        // opponents, money, hoods, businesses), then the colour
        let setup: Vec<u32> = v[16..26].iter().map(|x| x.1).collect();
        assert_eq!(setup, [0, 20, 100_000, 100, 640, 1, 1, 6000, 6, 1]);
        assert_eq!(v[26], ("DEFAULT_COLOUR", 0));
        // run 35 N: the leader, 0x5949C0's first-run zeros and names
        assert!(v[27..34].iter().map(|x| x.0).eq(LEADER_DWORDS) && v[27..34].iter().all(|x| x.1 == 0));
        let e = formats::tables::exe::ExeTexts::install();
        assert_eq!(d.strings(), [("DEFAULT_FIRSTNAME", e.leader_first.clone()), ("DEFAULT_SECONDNAME", e.leader_second.clone()), ("DEFAULT_NICKNAME", e.leader_nick.clone())]);
        let mut p = d;
        p.sfx_volume = 7;
        p.cd_mute = true;
        p.music.repeat_play = true;
        p.music.repeat_track = 4;
        p.music.current_track = 6;
        p.advanced[1] = false;
        p.setup.res = 800;
        p.setup.objective = 2;
        p.setup.money = 9000;
        p.setup.rules = sim::city_rules::CityRules::from_all_codes(2, 1, 2).with_hood_mix(1, 2).with_collection(2);
        p.setup.rules.g1 = true;
        p.setup.rules.ga16 = true;
        p.setup.rules.evaluate_block = true;
        p.setup.rules.civic_donations = true;
        p.setup.rules.rival_donations = true;
        p.setup.rules.rival_bribes = true;
        p.setup.rules.rival_cars = true;
        p.setup.rules.no_tips = true;
        p.colour = 3;
        p.leader = LeaderPrefs { gender: 1, ethnic: 5, head: 0x21, hair: 2, eyes: 6, nose: 1, mouth: 3, first: name14("Bonnie"), second: name14("Parker"), nick: name14("Gun Moll") };
        let vals = p.values();
        let strs = p.strings();
        let back = Prefs::from_values(|n| vals.iter().find(|(k, _)| *k == n).map(|v| v.1))
            .with_strings(|n| strs.iter().find(|(k, _)| *k == n).map(|v| v.1.clone()));
        assert_eq!(back, p);
        // a DWORD volume above 255 is its low byte; a bad track the default
        let odd = Prefs::from_values(|n| match n {
            "MIXER_SFX_VOLUME" => Some(0x1_2C),
            "CurrentTrack" => Some(0),
            "DEFAULT_SCREENRES" => Some(1280),
            "DEFAULT_HOODS" => Some(11),
            _ => None,
        });
        assert_eq!((odd.sfx_volume, odd.music.current_track), (0x2C, 2));
        assert_eq!((odd.setup.res, odd.setup.hoods), (640, 6), "values the menu cannot show: the defaults");
    }

    /// Run 35 N: the menu's leader from the registry values and back (0x63A550's packing; the head is the last
    /// face of the leader's sex).
    #[test]
    fn leader_round_trip() {
        let lp = LeaderPrefs { gender: 1, ethnic: 3, head: 0x2A, hair: 1, eyes: 5, nose: 1, mouth: 6, first: name14("Ma"), second: name14("Barker"), nick: name14("Kate") };
        let l = lp.apply(&crate::setup::Leader::default());
        assert!(l.female);
        assert_eq!((l.face_bits, l.female_face, l.male_face), (0x2A | 1 << 6 | 5 << 8 | 1 << 11 | 6 << 12, 0x2A, 0));
        assert_eq!(l.full_name(), "Ma \"Kate\" Barker");
        assert_eq!(LeaderPrefs::of(&l), lp);
        assert_eq!(LeaderPrefs::of(&crate::setup::Leader::default()), LeaderPrefs::default());
        assert_eq!(name_str(&name14("QzXyWvUtSrQpOnMl")), "QzXyWvUtSrQpO", "13 characters kept");
    }
}

#[cfg(test)]
mod sound_keys_tests {
    use super::*;
    use crate::audio::MusicSettings;

    /// The audio settings persist under the original's value names in OpenGOC's own per-user key: the Volume
    /// panel's two sliders and mutes (`MIXER_*`, defaults 200 / 100 /
    /// 0 / 0, docs/systems/audio.md §8) and the CD player's seven values (`RandomPlay` .. `RepeatTrack`, defaults
    /// 0, 1, 0, 0, 0, 2, 0, §6), plus Advanced Options' `SP_SOUND` / `SP_CD`. Values the game writes missing on the
    /// first run (0x4BB6C0 / 0x514D40) are the defaults here.
    #[test]
    fn the_audio_settings_use_the_originals_value_names_and_defaults() {
        let names: Vec<&str> = Prefs::default().values().into_iter().map(|(n, _)| n).collect();
        for n in [
            "MIXER_SFX_VOLUME",
            "MIXER_CD_VOLUME",
            "MIXER_SFX_MUTE",
            "MIXER_CD_MUTE",
            "RandomPlay",
            "ContPlay",
            "RepeatPlay",
            "GameAmbient",
            "InterfaceAmbient",
            "CurrentTrack",
            "RepeatTrack",
            "SP_SOUND",
            "SP_CD",
        ] {
            assert!(names.contains(&n), "{n} is one of the stored values: {names:?}");
        }
        let d = Prefs::default();
        let v = |n: &str| d.values().into_iter().find(|(k, _)| *k == n).map(|(_, v)| v);
        assert_eq!((v("MIXER_SFX_VOLUME"), v("MIXER_CD_VOLUME")), (Some(200), Some(100)), "the original's defaults");
        assert_eq!((v("MIXER_SFX_MUTE"), v("MIXER_CD_MUTE")), (Some(0), Some(0)));
        assert_eq!(
            (v("RandomPlay"), v("ContPlay"), v("RepeatPlay"), v("GameAmbient"), v("InterfaceAmbient"), v("CurrentTrack"), v("RepeatTrack")),
            (Some(0), Some(1), Some(0), Some(0), Some(0), Some(2), Some(0))
        );
        assert_eq!((v("SP_SOUND"), v("SP_CD")), (Some(1), Some(1)));
    }

    /// A Volume panel change (0x7049D0's `volume = min(255, (travel − pos)·256 / travel)` on both knobs) and the CD
    /// panel's presses (`cd_apply` 0x704BA0) reach the stored values: the sliders / mutes and the seven CD settings,
    /// and the stored values load back into the same preferences (the round trip the registry does).
    #[test]
    fn volume_and_cd_panel_changes_round_trip_through_the_stored_values() {
        // Volume panel: drag the SFX knob to the middle of the 243-pixel travel; both volumes are set from both knobs
        let travel = TRAVEL_800;
        let pos = travel / 2;
        let volume = slider_volume(pos, travel);
        assert_eq!(volume, 128, "the middle of the travel is 128 of 255");
        assert_eq!(slider_pos(volume, travel), travel - (i32::from(volume) * travel >> 8), "and back");
        let mut p = Prefs { sfx_volume: volume, cd_volume: volume, sfx_mute: true, ..Prefs::default() };
        // CD panel: Random Play on (one of three), Ambient in City on, a track chosen
        let mut m = p.music;
        let restart = crate::organiser::soundopts::cd_apply(&mut m, [true, false, false], [true, false], 4);
        p.music = m;
        assert!(restart, "a chosen track restarts the music (0x704BA0)");
        // Random Play alone stays on; the chosen track makes the *next* one it (current = sel - 1, repeat = sel)
        assert!(p.music.random_play && !p.music.cont_play && p.music.game_ambient && p.music.current_track == 3 && p.music.repeat_track == 4);
        // the values a registry write makes, read back by `Prefs::from_values`
        let written = p.values();
        let back = Prefs::from_values(|n| written.iter().find(|(k, _)| *k == n).map(|(_, v)| *v));
        assert_eq!(back.sfx_volume, 128);
        assert_eq!((back.cd_volume, back.sfx_mute), (128, true));
        assert_eq!(back.music, p.music, "the seven CD values round trip: {:?}", back.music);
        // an absent value keeps its default (the original writes its defaults when the keys are missing)
        let empty = Prefs::from_values(|_| None);
        assert_eq!((empty.sfx_volume, empty.cd_volume), (200, 100));
        assert_eq!(empty.music, MusicSettings::default());
        // the port's own key: the original's HKLM is never written (docs/systems/audio.md §8)
        assert_eq!(KEY, r"SOFTWARE\OpenGOC");
    }
}
