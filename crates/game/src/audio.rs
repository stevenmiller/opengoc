// SPDX-License-Identifier: GPL-3.0-or-later
//! Sound and music of the front end (docs/systems/audio.md).
//!
//! - Interface sounds `Sound\Click.raw`, `NotValid.raw`, `IncommingMessage.raw`, loaded at start-up like the
//!   original (`Sound_init` 0x6A57B0) and played at loudness 2000 of `Data\Log.dat` (−14.32 dB), centre pan.
//! - Music: the original plays CD-audio tracks 2..7 through MCI (CD player object 0x7C48AC); the store release
//!   replaces the CD with `Music\N.mp3`, N = track − 1: the files' `MCDI` tag (the same table of contents in all
//!   seven) lists 7 audio tracks from sector 0x20492 (after a 29-minute data track 1) to the lead-out 0x3AE4B, and
//!   the files' `TRCK` 1..7 follow its lengths (1.mp3 = 0x4731 sectors ≈ 4:03, 7.mp3 = 0x386 ≈ 12 s), so CD track
//!   k = file k − 1. Run 50 f4, patch.dll (the store `mciSendCommandA` hook) read: it opens `Music\%d.mp3` for
//!   i + 1, i = 0..6, into a device table, and its play takes the `MCI_TMSF` track byte − 2 (0..6, else refused) as
//!   the table index: track k plays `Music\(k − 1).mp3`. Track choice = [`next_track`] (port of
//!   `CD_next_track` 0x515B40).
//! - [`positional`] = `Sound_position_volume` 0x6AA240 (distance fade of street sounds), used by the ambient
//!   scan, which also plays the simulation's queued one-shot sounds ([`Audio::street_ambient`]).
//! - Speech: the simulation's `Speech_say` 0x6ABEA0 requests ([`Audio::speech`]) go through the three phrase slots
//!   of `Speech_tick` 0x6AC400 ([`Speech`]) and play `Samples\Male|Female\<name>.wav` at full volume.
//!
//! - Volumes (prefs.rs, the Game Options page's Volume panel, organiser/soundopts.rs): the original sets the Windows
//!   mixer's wave-out and CD lines; here [`Audio::apply_prefs`] scales the game's own mixer (every sound effect,
//!   speech, interface and test sound) and the music's MCI volume, every frame, without touching Windows' volume.
//!
//! Nothing here opens a device unless [`Audio::open`] is called: tests and `--png` never do, `--mute` skips it.

/// What a play call was for ([`Play::sound`]): the interface sounds by name, a Sound.dat sample by its index, or a
/// WAV file by its path. The tests read these instead of listening, so the game's own sound ids are what they assert.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    /// `Sound\Click.raw` (0x6ABA10).
    Click,
    /// `Sound\NotValid.raw` (0x6ABA30).
    NotValid,
    /// `Sound\IncommingMessage.raw` (0x6ABA50).
    Incoming,
    /// `Sound\Test.wav` (the Volume panel's Test button, 0x5EBCF0 zone 0x8B).
    Test,
    /// A Sound.dat sample index (street ambience, one-shot kind / bomb / fire / marker, the ambient scan).
    Sample(usize),
    /// A WAV file of the install (`Samples\Male\OkNormal1.wav`, the organiser's lines, ...).
    Wav(String),
}

/// One play call the audio layer made: what, and the mixer parameters it asked for (DirectSound units, as the
/// original passes them: volume and pan in hundredths of a decibel, pan attenuating the opposite channel).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Play {
    pub sound: Sound,
    pub volume_cb: i32,
    pub pan_cb: i32,
    pub looping: bool,
}

/// The audio backend: the real device, or a **recording** one for headless tests ([`Audio::open_recording`]): no
/// device is opened, every play call is logged with its parameters, and a recorded voice counts as playing until
/// [`Audio::end_voices`] is called (so the rules that depend on a voice still playing - the NotValid buffer not
/// restarting, the ambient scan keeping a voice - are testable too).
enum Backend {
    Device(AudioOut),
    Record(Recorder),
}

#[derive(Default)]
struct Recorder {
    log: std::cell::RefCell<Vec<Play>>,
    voices: std::cell::RefCell<HashMap<VoiceId, Play>>,
    next: std::cell::Cell<u64>,
}

impl Backend {
    fn play(&self, sound: Sound, pcm: &Pcm, volume_cb: i32, pan_cb: i32, looping: bool) -> VoiceId {
        match self {
            Backend::Device(out) => out.mixer().play(pcm, volume_cb, pan_cb, looping),
            Backend::Record(rec) => {
                let id = VoiceId(rec.next.get() + 1);
                rec.next.set(id.0);
                let p = Play { sound, volume_cb, pan_cb, looping };
                rec.log.borrow_mut().push(p.clone());
                rec.voices.borrow_mut().insert(id, p);
                id
            }
        }
    }

    fn is_playing(&self, id: VoiceId) -> bool {
        match self {
            Backend::Device(out) => out.mixer().is_playing(id),
            Backend::Record(rec) => rec.voices.borrow().contains_key(&id),
        }
    }

    fn stop(&self, id: VoiceId) {
        match self {
            Backend::Device(out) => out.mixer().stop(id),
            Backend::Record(rec) => {
                rec.voices.borrow_mut().remove(&id);
            }
        }
    }

    fn set(&self, id: VoiceId, volume_cb: i32, pan_cb: i32) {
        match self {
            Backend::Device(out) => out.mixer().set(id, volume_cb, pan_cb),
            Backend::Record(rec) => {
                // a parameter update of a playing voice (0x6AABD0), not a new play: no log entry
                if let Some(p) = rec.voices.borrow_mut().get_mut(&id) {
                    p.volume_cb = volume_cb;
                    p.pan_cb = pan_cb;
                }
            }
        }
    }

    fn set_frequency(&self, id: VoiceId, frequency_hz: u32) {
        if let Backend::Device(out) = self {
            out.mixer().set_frequency(id, frequency_hz);
        }
    }

    fn set_master(&self, gain: f32) {
        if let Backend::Device(out) = self {
            out.mixer().master = gain;
        }
    }

    fn set_paused(&self, paused: bool) {
        if let Backend::Device(out) = self {
            out.mixer().paused = paused;
        }
    }
}

use formats::sound::LogTable;
use formats::GameDir;
use platform::audio::{AudioOut, Music, Pcm, VoiceId};
use sim::rng::CrtRng;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The music options (read by the CD player constructor 0x514D40; the defaults are what it writes when the
/// values are missing; OpenGOC keeps them in prefs.rs, the CD panel
/// changes them: organiser/soundopts.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicSettings {
    /// `RandomPlay` (+0): random track 2..5, never the current one.
    pub random_play: bool,
    /// `ContPlay` (+1): the CD panel's continuous play (the third of its Random / Continuous / Repeat buttons);
    /// the player never reads it: sequential play is what it does without random and repeat. 0x704BA0 sets it when
    /// no mode is on.
    pub cont_play: bool,
    /// `RepeatPlay` (+2): always play `repeat_track`.
    pub repeat_play: bool,
    /// `GameAmbient` (+3): in the city (window layer 0) play the ambient tracks 6..7 instead of the music.
    pub game_ambient: bool,
    /// `InterfaceAmbient` (+4): the same in the organiser (layer 1).
    pub interface_ambient: bool,
    /// `CurrentTrack` (+8): the CD track playing now (2..7).
    pub current_track: u32,
    /// `RepeatTrack` (+0xC).
    pub repeat_track: u32,
}

impl Default for MusicSettings {
    fn default() -> Self {
        MusicSettings {
            random_play: false,
            cont_play: true,
            repeat_play: false,
            game_ambient: false,
            interface_ambient: false,
            current_track: 2,
            repeat_track: 0,
        }
    }
}

/// `CD_next_track` 0x515B40: picks (and stores as current) the track to play when one ends, for the window layer
/// on top (0 city, 1 organiser; 0x704E10 passes `Window_current_layer`). Random play uses the C-runtime `rand`.
pub fn next_track(s: &mut MusicSettings, layer: u8, rng: &mut CrtRng) -> u32 {
    let ambient = if layer == 0 { s.game_ambient } else { s.interface_ambient };
    if ambient {
        // ambient tracks 6..7, alternating
        if s.current_track < 6 || s.current_track + 1 > 7 {
            s.current_track = 6;
        } else {
            s.current_track += 1;
        }
        return s.current_track;
    }
    if !s.random_play {
        if s.repeat_play {
            s.current_track = s.repeat_track;
            return s.current_track;
        }
        s.current_track += 1;
        if s.current_track > 5 {
            s.current_track = 2;
        }
        return s.current_track;
    }
    let cur = s.current_track as i32;
    let r = loop {
        let r = loop {
            let r = rng.next() & 7;
            if cur - r != 2 {
                break r;
            }
        };
        if r <= 3 {
            break r;
        }
    };
    s.current_track = r as u32 + 2;
    s.current_track
}

/// The store file for a CD track (track − 1: the files' `MCDI` table of contents, see the module doc).
fn music_file(g: &GameDir, track: u32) -> Option<PathBuf> {
    g.path_cat(formats::AssetCategory::Music, &format!("Music/{}.mp3", track.saturating_sub(1))).ok()
}

/// Result of [`positional`]: loudness 0..4999 (for `Data\Log.dat`), distance from the screen centre and the
/// horizontal offset used for the pan (`+0x36`, screen centre x − sound x).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heard {
    pub loudness: u16,
    pub distance: i32,
    pub pan_offset: i16,
}

/// `Sound_apply_voice` 0x6AABD0: sample Doppler byte `+0x1C` times the change from the previous distance,
/// clamped to ±400, scaled by the current distance with 12 fractional bits and added to 22050 Hz. The original
/// initializes the previous distance to zero, which leaves the first update at the base rate.
pub fn doppler_frequency(factor: u8, previous_distance: i32, distance: i32) -> u32 {
    if previous_distance == 0 || factor == 0 {
        return formats::sound::SAMPLE_RATE;
    }
    let delta = (i32::from(factor) * distance.saturating_sub(previous_distance)).clamp(-400, 400);
    (formats::sound::SAMPLE_RATE as i32 + ((delta * distance) >> 12)).max(0) as u32
}

/// `Sound_position_volume` 0x6AA240: where a sound at world pixel (`x`, `y`) lands on a `w`×`h` screen whose
/// scroll position is (`cam_x`, `cam_y`) (`view` 0 / 1 = the two street-view orientations), and how loud it is:
/// full `loudness` up to `full` pixels from the screen centre, fading linearly to 0 at `max`, not heard beyond.
#[allow(clippy::too_many_arguments)]
pub fn positional(x: i32, y: i32, cam_x: i32, cam_y: i32, view: u8, w: i32, h: i32, loudness: u16, max: i32, full: i32) -> Option<Heard> {
    let (sx, sy) = if view == 0 {
        (x - cam_x + y, (y - x) / 2 - cam_y - 0x30)
    } else {
        (cam_x - x - y, (x - y) / 2 + cam_y - 0x90)
    };
    let distance = isqrt_dist(sx, sy, w >> 1, h >> 1);
    let pan_offset = ((w >> 1) as i16).wrapping_sub(sx as i16);
    if max < distance {
        return None;
    }
    let loudness = if full <= distance {
        let k = (((distance - full) * 0x100) / (max - full)) as u32;
        loudness.wrapping_sub(((k * loudness as u32) >> 8) as u16)
    } else {
        loudness
    };
    Some(Heard { loudness, distance, pan_offset })
}

/// 0x6AA590: integer square root of the squared distance between two points (bit-by-bit, rounds down).
fn isqrt_dist(x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    let dx = (x0 - x1).unsigned_abs() as u64;
    let dy = (y0 - y1).unsigned_abs() as u64;
    let sq = dx * dx + dy * dy;
    // disassembly run 47 V: a sum of 2^32 or more (`ADC EDX` non-zero) jumps to the epilogue with EAX = the low 32
    // bits of the sum (0x6AA60E); below 2 EAX is the sum itself. Not reachable in play: map positions are far
    // below 65536 sub-units apart.
    if sq >> 32 != 0 || sq < 2 {
        return sq as u32 as i32;
    }
    let sq = sq as u32;
    let mut bit = 31 - sq.leading_zeros();
    bit >>= 1;
    let mut root = 1u32 << bit;
    let mut rsq = root << bit;
    let mut half = root;
    while bit > 0 {
        bit -= 1;
        half >>= 1;
        let t = ((root * 2 + half) << bit) + rsq;
        if t <= sq {
            root += half;
            rsq = t;
        }
    }
    root as i32
}

/// DirectSound pan for a pan offset (0x6AABD0): `Log[4999 − min(|offset|·20, 4999)]`, negative to the left.
pub fn pan_centibels(log: &LogTable, pan_offset: i16) -> i32 {
    let k = (pan_offset as i32).abs() * 20;
    let v = log.centibels(4999 - k.min(4999));
    if pan_offset < 0 {
        -v
    } else {
        v
    }
}

/// Loudness of the interface sounds: the sound manager's `+0x100C` = `Log.dat` entry 2000 (0x6A57B0).
const UI_LOUDNESS: i32 = 2000;

/// `Speech_tick` 0x6AC400: the first phrase plays only when its speaker is less than 0x217 (535) px from the screen
/// centre (the distance of 0x6AA240); otherwise all three are dropped.
pub const SPEECH_HEARD: i32 = 0x217;

/// The speech state of `g_sound`: the three phrase slots `+0x2810/+0x2814/+0x2818` (name, voice `+0x281C..E`), the
/// position of the first (`+0x2808`, `+0x280C`) and whether a phrase plays (`+0x2804` != -1). The playing itself
/// is the caller's ([`Speech::tick`] says what to start), so the slot logic is tested without a device.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Speech {
    pub slots: [Option<(&'static str, bool)>; 3],
    pub pos: (i32, i32),
    pub playing: bool,
}

/// What [`Speech::tick`] wants done this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechStep {
    Nothing,
    /// Start this phrase (`Samples\Male|Female\<name>.wav`; true = female).
    Play(&'static str, bool),
}

impl Speech {
    /// `Speech_say` 0x6ABEA0, the checks the simulation cannot see: nothing while a phrase plays; else each empty
    /// slot takes its phrase (the first also the position). The simulation already checked sound, speed and a
    /// name for phrase 1.
    pub fn say(&mut self, e: &sim::tick::sounds::SpeechEvent) {
        use sim::tick::sounds::phrase_name;
        if self.playing {
            return;
        }
        let Some(first) = phrase_name(e.phrases[0].id) else { return };
        if self.slots[0].is_none() {
            self.slots[0] = Some((first, e.phrases[0].female != 0));
            self.pos = (e.x, e.y);
        }
        for i in 1..3 {
            if self.slots[i].is_none() {
                if let Some(n) = phrase_name(e.phrases[i].id) {
                    self.slots[i] = Some((n, e.phrases[i].female != 0));
                }
            }
        }
    }

    /// `Speech_tick` 0x6AC400, once per frame: `finished` = the playing phrase has ended, `distance` = the first
    /// speaker's distance from the screen centre. The first slot that holds a phrase is played, or freed once its
    /// playing has finished (one step per frame, as the original); a first phrase out of earshot drops all three.
    pub fn tick(&mut self, finished: bool, distance: impl FnOnce((i32, i32)) -> i32) -> SpeechStep {
        let Some(i) = self.slots.iter().position(Option::is_some) else { return SpeechStep::Nothing };
        if self.playing {
            if finished {
                self.playing = false;
                self.slots[i] = None;
            }
            return SpeechStep::Nothing;
        }
        if i == 0 && distance(self.pos) >= SPEECH_HEARD {
            self.slots = [None; 3];
            return SpeechStep::Nothing;
        }
        let (name, female) = self.slots[i].unwrap();
        self.playing = true;
        SpeechStep::Play(name, female)
    }
}

/// A speech WAV as PCM (16-bit or 8-bit, mono or stereo -> mono). Also the front end's tutorial narrations.
pub(crate) fn wav_pcm(data: &[u8]) -> Option<Pcm> {
    let w = formats::sound::parse_wav(data).ok()?;
    if w.format != 1 || w.channels == 0 {
        return None;
    }
    let ch = usize::from(w.channels);
    let samples: Vec<i16> = match w.bits {
        16 => w.data.as_chunks::<2>().0.chunks(ch).map(|f| (f.iter().map(|c| i32::from(i16::from_le_bytes(*c))).sum::<i32>() / ch as i32) as i16).collect(),
        8 => w.data.chunks(ch).map(|f| ((f.iter().map(|&b| i32::from(b) - 128).sum::<i32>() / ch as i32) << 8) as i16).collect(),
        _ => return None,
    };
    Some(Pcm { samples: samples.into(), rate: w.rate })
}

/// The open sound device with the interface sounds and the music player.
pub struct Audio {
    out: Backend,
    click: Pcm,
    not_valid: Pcm,
    incoming: Pcm,
    /// The NotValid voice: one DirectSound buffer, so `Snd_play` (`Play` without a rewind) while it still plays
    /// does not start it again (a held refused street click calls 0x6ABA30 every frame).
    not_valid_voice: std::cell::Cell<Option<VoiceId>>,
    ui_cb: i32,
    /// The CD player (music).
    music: Option<MusicPlayer>,
    /// `Sound\Test.wav` of the Volume panel's Test button (0x5EBCF0 zone 0x8B) and its voice.
    test: Option<Pcm>,
    test_voice: Option<VoiceId>,
    game: GameDir,
    log: LogTable,
    /// Sound.dat (header, samples) and the samples as PCM, for the ambient street sounds (ambient.rs).
    bank: Option<(formats::sound::SoundBank, Vec<Pcm>)>,
    /// Ambient voices playing by candidate record (ambient.rs [`crate::ambient::Key`]): (sample, voice).
    ambient: HashMap<crate::ambient::Key, (usize, VoiceId)>,
    /// Non-looping ambient voices left to play out after their record lost them (`Sound_start_top` 0x6A86A0).
    orphans: Vec<VoiceId>,
    /// The scan's candidate state kept between frames (ambient.rs).
    scan: crate::ambient::Scan,
    /// The scan's clock (`GetTickCount` of `g_sound +0x60`): milliseconds since the device opened.
    epoch: Instant,
    /// The speech slots and the voice playing a phrase.
    speech: Speech,
    speech_voice: Option<VoiceId>,
    /// Loaded speech WAVs by path (`None`: missing / unreadable, as the original's silent failure).
    wavs: HashMap<String, Option<Pcm>>,
    /// The organiser's sample (`+0x33EC`, 0x5BBEE0 → 0x7301E0): a new one only once it is done.
    org_voice: Option<VoiceId>,
    /// The loading screens' construction noises (0x702270): the five files × three copies, loaded on the first tick,
    /// and the voice each copy holds (0x702470's timer).
    construction: Option<Vec<(String, Option<Pcm>)>>,
    construction_voices: Vec<Option<VoiceId>>,
}

impl Audio {
    /// Opens the default sound device and loads the interface sounds. Errors are for a message only; the game
    /// runs on without sound.
    pub fn open(g: &GameDir) -> Result<Audio, String> {
        Audio::open_backend(g, None)
    }

    /// The **recording** backend ([`Backend::Record`]): no sound device is opened; every play call goes to the log
    /// ([`Audio::recorded`]) with its sound id and parameters, and its voices count as playing until
    /// [`Audio::end_voices`]. The sounds themselves still load from the install (the sample ids are Sound.dat's).
    #[cfg(test)]
    pub fn open_recording(g: &GameDir) -> Result<Audio, String> {
        Audio::open_backend(g, Some(Recorder::default()))
    }

    fn open_backend(g: &GameDir, recorder: Option<Recorder>) -> Result<Audio, String> {
        let raw = |p: &str| g.read_cat(formats::AssetCategory::Sound, p).map(|d| Pcm::from_le_bytes(&d, formats::sound::SAMPLE_RATE)).map_err(|e| e.to_string());
        // A strict art-only pack can also supply its own mixer curve.
        // Preserve the default, mixed and install sources for other starts.
        let curve = if g.is_independent() || (!g.has_mixed_pack() && g.pack_has("synth-audio.sha256")) {
            g.pack_file("Data/Log.dat").map_err(|e| e.to_string())?.ok_or("this pack has no sound curve")?
        } else {
            g.read("Data/Log.dat").map_err(|e| e.to_string())?
        };
        let log = LogTable::parse(&curve).map_err(|e| e.to_string())?;
        let (click, not_valid, incoming) = (raw("Sound/Click.raw")?, raw("Sound/NotValid.raw")?, raw("Sound/IncommingMessage.raw")?);
        let out = match recorder {
            Some(rec) => Backend::Record(rec),
            None => Backend::Device(AudioOut::open()?),
        };
        out.set_master(crate::prefs::get().sfx_gain());
        let bank = g.read_cat(formats::AssetCategory::Sound, "Sound/Sound.dat").ok().and_then(|d| {
            let b = formats::sound::parse_bank(&d).ok()?;
            let pcm = b.samples.iter().map(|s| Pcm::from_le_bytes(formats::sound::sample_data(&d, s), formats::sound::SAMPLE_RATE)).collect();
            Some((b, pcm))
        });
        Ok(Audio {
            out,
            click,
            not_valid,
            incoming,
            not_valid_voice: std::cell::Cell::new(None),
            ui_cb: log.centibels(UI_LOUDNESS),
            music: MusicPlayer::new(g, 1),
            test: g.read_cat(formats::AssetCategory::Sound, "Sound/Test.wav").ok().and_then(|d| wav_pcm(&d)),
            test_voice: None,
            game: g.clone(),
            log,
            bank,
            ambient: HashMap::new(),
            orphans: Vec::new(),
            scan: crate::ambient::Scan::default(),
            epoch: Instant::now(),
            speech: Speech::default(),
            speech_voice: None,
            wavs: HashMap::new(),
            org_voice: None,
            construction: None,
            construction_voices: Vec::new(),
        })
    }

    /// The recording backend's log since the last [`Audio::clear_recorded`]: every play call with its sound id and
    /// mixer parameters (empty on the device backend).
    #[cfg(test)]
    pub fn recorded(&self) -> Vec<Play> {
        match &self.out {
            Backend::Record(rec) => rec.log.borrow().clone(),
            Backend::Device(_) => Vec::new(),
        }
    }

    /// Forget the recorded calls and end every recorded voice (the device backend ignores it).
    #[cfg(test)]
    pub fn clear_recorded(&self) {
        if let Backend::Record(rec) = &self.out {
            rec.log.borrow_mut().clear();
            rec.voices.borrow_mut().clear();
        }
    }

    /// Every recorded voice has finished (the next frame's `is_playing` answers false).
    #[cfg(test)]
    pub fn end_voices(&self) {
        if let Backend::Record(rec) = &self.out {
            rec.voices.borrow_mut().clear();
        }
    }

    /// Play through the backend, logging `sound` in a recording.
    fn play(&self, sound: Sound, pcm: &Pcm, volume_cb: i32, pan_cb: i32, looping: bool) -> VoiceId {
        self.out.play(sound, pcm, volume_cb, pan_cb, looping)
    }

    fn ui(&self, sound: Sound, pcm: &Pcm) {
        self.play(sound, pcm, self.ui_cb, 0, false);
    }

    /// `Sound_click` 0x6ABA10 (button presses, 0x74DF90).
    pub fn click(&self) {
        self.ui(Sound::Click, &self.click);
    }

    /// `Sound_not_valid` 0x6ABA30 (a refused action, e.g. 0x70C6D0): `Snd_play` 0x40217B = the buffer's `Play`,
    /// which leaves a playing buffer as it is.
    pub fn not_valid(&self) {
        if self.not_valid_voice.get().is_some_and(|v| self.out.is_playing(v)) {
            return;
        }
        self.not_valid_voice.set(Some(self.play(Sound::NotValid, &self.not_valid, self.ui_cb, 0, false)));
    }

    /// `Sound_incoming_message` 0x6ABA50 (a new message for the player's gang, 0x481C20).
    pub fn incoming_message(&self) {
        self.ui(Sound::Incoming, &self.incoming);
    }

    /// Once per frame while the street view shows: the simulation's one-shot requests of the frame join the queue
    /// (`Sound_play_kind` 0x6ABCA0 / `Sound_bomb` / `Sound_fire` / `Sound_marker` -> `Sound_queue_at` 0x6AB6B0),
    /// then the ambient scan (ambient.rs) gives the records that hold a voice: a start plays the sample (looping
    /// when its Sound.dat flag says so), a kept voice gets the record's volume `Log[loudness]` and pan (0x6AABD0),
    /// every other voice stops. The requests take part in the scan like the street's sounds: they join the records
    /// at the cycle's merge (`Sound_play_kind`) or at once (the others force a rebuild) and compete for the same
    /// 5 voices (run 51 f).
    pub fn street_ambient(&mut self, w: &sim::world::World, view: &crate::street::StreetView, events: &[sim::tick::sounds::SoundEvent]) {
        let Some((bank, pcm)) = &self.bank else { return };
        let (max, pcm) = ((bank.header.raw[9] as usize).clamp(1, 16), pcm.clone());
        let now = self.epoch.elapsed().as_millis() as u64;
        for e in events {
            self.scan.queue(e, bank, now);
        }
        let out = &self.out;
        let ambient = &self.ambient;
        // the scan asks whether a record's voice still plays; the closure needs the backend (not `&mut self`)
        let voices = crate::ambient::scan(w, view, bank, max, &mut self.scan, now, |k| ambient.get(&k).is_some_and(|&(_, v)| out.is_playing(v)));
        self.apply_voices(&voices, &pcm);
    }

    /// The City Plan's / Rooftop view's `Sound_scan_map` 0x6A6D60: map objects around the view's centre and the
    /// queued one-shots of the frame, with the same five voices as the street view. `view` is the plan's centre as
    /// a street-view scroll ([`crate::street::StreetView::scroll_for`]).
    pub fn plan_ambient(&mut self, w: &sim::world::World, view: &crate::street::StreetView, events: &[sim::tick::sounds::SoundEvent]) {
        let Some((bank, pcm)) = &self.bank else { return };
        let (max, pcm) = ((bank.header.raw[9] as usize).clamp(1, 16), pcm.clone());
        let now = self.epoch.elapsed().as_millis() as u64;
        for e in events {
            self.scan.queue(e, bank, now);
        }
        let out = &self.out;
        let ambient = &self.ambient;
        let voices = crate::ambient::plan_scan(w, view, bank, max, &mut self.scan, now, |k| ambient.get(&k).is_some_and(|&(_, v)| out.is_playing(v)));
        self.apply_voices(&voices, &pcm);
    }

    /// Start / update / stop the ambient voices of a scan frame: a record asking for a start plays its sample
    /// (looping when Sound.dat says so), a kept record gets the frame's volume `Log[loudness]` and pan, the rest
    /// stop (or play out when they are non-looping, 0x6A86A0).
    fn apply_voices(&mut self, voices: &[crate::ambient::Voice], pcm: &[Pcm]) {
        let mut old = std::mem::take(&mut self.ambient);
        for v in voices {
            let vol = self.log.centibels(i32::from(v.loudness));
            let pan = pan_centibels(&self.log, v.pan);
            let prev = old.remove(&v.key);
            if v.start {
                if let Some((_, id)) = prev {
                    self.out.stop(id);
                }
                let Some(p) = pcm.get(v.sample) else { continue };
                let id = self.play(Sound::Sample(v.sample), p, vol, pan, v.looping);
                self.out.set_frequency(id, v.frequency_hz);
                self.ambient.insert(v.key, (v.sample, id));
            } else if let Some((s, id)) = prev {
                self.out.set(id, vol, pan);
                self.out.set_frequency(id, v.frequency_hz);
                self.ambient.insert(v.key, (s, id));
            }
        }
        // a non-looping voice whose record lost it plays to its end (0x6A86A0); the rest stop
        self.orphans.retain(|&v| self.out.is_playing(v));
        for (k, (_, id)) in old {
            if self.scan.play_out().contains(&k) {
                self.orphans.push(id);
            } else {
                self.out.stop(id);
            }
        }
    }

    /// The simulation's speeches (`Speech_say` 0x6ABEA0) into the phrase slots, then one `Speech_tick` 0x6AC400
    /// step: the phrase files play at full volume and centre (`Snd_play_wav_file` with no parameters); the first
    /// only within [`SPEECH_HEARD`] px of the street view's screen centre.
    pub fn speech(&mut self, events: &[sim::tick::sounds::SpeechEvent], view: &crate::street::StreetView) {
        for e in events {
            self.speech.say(e);
        }
        let finished = self.speech_voice.is_none_or(|v| !self.out.is_playing(v));
        let dist = |(x, y): (i32, i32)| positional(x, y, view.sx, view.sy, view.flip as u8, view.w, view.h, 0, i32::MAX, i32::MAX).map_or(i32::MAX, |h| h.distance);
        let step = self.speech.tick(finished, dist);
        if !self.speech.playing {
            self.speech_voice = None;
        }
        if let SpeechStep::Play(name, female) = step {
            let path = format!("Samples/{}/{name}.wav", if female { "Female" } else { "Male" });
            let game = &self.game;
            let pcm = self.wavs.entry(path.clone()).or_insert_with(|| game.read_cat(formats::AssetCategory::Sound, &path).ok().and_then(|d| wav_pcm(&d))).clone();
            // a file that does not open fails silently (the slot is freed on the next frame)
            self.speech_voice = pcm.map(|p| self.play(Sound::Wav(path.clone()), &p, 0, 0, false));
        }
    }

    /// The organiser's speech sample (0x5BBEE0: a job card's failed give, `Samples\Male|Female\<name>.wav` at full
    /// volume and centre), only while organiser `+0x33EC` = −1 (no earlier one still playing).
    pub fn org_sample(&mut self, name: &str, female: bool) {
        if self.org_voice.is_some_and(|v| self.out.is_playing(v)) {
            return;
        }
        let path = format!("Samples/{}/{name}.wav", if female { "Female" } else { "Male" });
        let game = &self.game;
        let pcm = self.wavs.entry(path.clone()).or_insert_with(|| game.read_cat(formats::AssetCategory::Sound, &path).ok().and_then(|d| wav_pcm(&d))).clone();
        self.org_voice = pcm.map(|p| self.play(Sound::Wav(path.clone()), &p, 0, 0, false));
    }

    /// An organiser sample file (`Snd_play_wav_file` 0x7301E0 on organiser `+0x33EC`: full volume, centre), only
    /// while no earlier one plays; a file the game does not have plays nothing (the original fails silently).
    pub fn org_wav(&mut self, path: &str) {
        if self.org_voice.is_some_and(|v| self.out.is_playing(v)) {
            return;
        }
        let game = &self.game;
        let pcm = self.wavs.entry(path.to_string()).or_insert_with(|| game.read_cat(formats::AssetCategory::Sound, path).ok().and_then(|d| wav_pcm(&d))).clone();
        self.org_voice = pcm.map(|p| self.play(Sound::Wav(path.to_string()), &p, 0, 0, false));
    }

    /// `Sound_stop_all` 0x6ABA70 for the ambient voices (City Plan, organiser, paused), the scan's records and the
    /// queued requests. It leaves the speech alone (0x6ABA70 frees the request lists `+0x2C` / `+0x34`, releases the
    /// voices of the list `*this`, deletes the request list `+0x2784`; the phrase plays through its own WAV handle
    /// `+0x2804` with the slots `+0x2810..+0x2818`, `Speech_tick` 0x6AC400): a phrase plays out, the queued ones stay
    /// queued. Called every frame outside the street view, so the requests made there are dropped (in the City Plan
    /// the original's `Sound_scan_map` 0x6A6D60, not ported, takes them like the street scan).
    pub fn stop_ambient(&mut self) {
        for (_, (_, v)) in self.ambient.drain() {
            self.out.stop(v);
        }
        for v in self.orphans.drain(..) {
            self.out.stop(v);
        }
        self.scan.clear();
    }

    /// Entering the game (`App_start_game` 0x72BA90 -> 0x515CD0): play the current track ([`MusicPlayer::start`]).
    pub fn start_music(&mut self) {
        if let Some(music) = &mut self.music {
            music.start();
        }
    }

    /// The volumes of prefs.rs on the game's own output: the mixer's master gain (sound effects, speech, interface
    /// and test sounds) and the music's MCI volume (only when it changed). The original writes the Windows mixer
    /// instead (prefs.rs).
    pub fn apply_prefs(&mut self) {
        self.out.set_master(crate::prefs::get().sfx_gain());
        if let Some(music) = &mut self.music {
            music.apply_volume();
        }
    }

    /// The CD panel changed the play mode or the track (0x704BA0 → `CD_next_track(1)`): the next track for the
    /// organiser now.
    pub fn restart_music(&mut self) {
        if let Some(music) = &mut self.music {
            music.restart();
        }
    }

    /// One step of 0x702270 / 0x702470 while a game loads: the five construction `.raw` files, three copies each,
    /// every copy not playing drawing the C-runtime rand (see [`construction_voice`]) and playing its file once at
    /// the rolled volume and pan. Called once per loading frame; the port's own loads are instant, so it is wired
    /// into the start-up animation only.
    pub fn construction_tick(&mut self) {
        if self.construction.is_none() {
            let mut v = Vec::new();
            for name in CONSTRUCTION_FILES {
                for _ in 0..CONSTRUCTION_COPIES {
                    let path = format!("Sound/{name}.raw");
                    let pcm = self.game.read_cat(formats::AssetCategory::Sound, &path).ok().map(|d| Pcm::from_le_bytes(&d, formats::sound::SAMPLE_RATE));
                    v.push((path, pcm));
                }
            }
            self.construction_voices = vec![None; v.len()];
            self.construction = Some(v);
        }
        let Some(pcm) = self.construction.as_ref() else { return };
        for i in 0..pcm.len() {
            if self.construction_voices[i].is_some_and(|v| self.out.is_playing(v)) {
                continue;
            }
            let Some((volume, pan)) = crate::crt::with_main(|rng| construction_voice(true, rng)) else { continue };
            let Some((path, Some(sample))) = pcm.get(i) else { continue };
            self.construction_voices[i] = Some(self.play(Sound::Wav(path.clone()), sample, volume, pan, false));
        }
    }

    /// The loading screen is gone: its construction noises end with it. Original 0x703BC0 stops the timer with
    /// 0x702520 and then destroys its local sound owner (0x703E5C -> 0x702230), which releases every loaded buffer
    /// through 0x733650. The port caches the decoded samples but stops their voices here (docs/status/todo-verify.md).
    pub fn construction_stop(&mut self) {
        for v in self.construction_voices.iter_mut().filter_map(Option::take) {
            self.out.stop(v);
        }
    }

    /// The Volume panel's Test button (0x5EBCF0 zone 0x8B): `Sound\Test.wav` through `Snd_play_wav_file` 0x7301E0
    /// (flags 0x17, frequency 22050, volume and pan 0: full volume, centre), looping until pressed again or the panel
    /// closes (0x703A20 → 0x730CB0). Flag 0x10 is the loop (run 35 E): 0x7301E0 stores it in the stream record
    /// `+0x24`; the refill 0x731640 at the end of the data seeks back to its start and reads on when it is set
    /// (silence and the end mark otherwise). The menu's narrations pass 7 and play once.
    pub fn test_sound(&mut self, on: bool) {
        if !on && self.test_voice.is_none() {
            return;
        }
        if let Some(v) = self.test_voice.take() {
            self.out.stop(v);
        }
        if let (true, Some(p)) = (on, &self.test) {
            self.test_voice = Some(self.play(Sound::Test, p, 0, 0, true));
        }
    }

    /// Once per frame: the volumes ([`Self::apply_prefs`]); entering / leaving the organiser with different ambient
    /// settings for the city and the organiser re-picks the music (0x738AA0 / 0x738C50); when the track has ended,
    /// the next one for `layer` (0 city, 1 organiser; 0x704E10).
    pub fn update(&mut self, layer: u8) {
        self.apply_prefs();
        if let Some(music) = &mut self.music {
            music.update(layer);
        }
    }

    /// The window lost / got back the focus: the sound manager's suspend 0x732F50 (every playing buffer stopped
    /// where it is; `App_focus_lost` 0x72DD90's caller 0x72DE90) and resume 0x7329B0 (0x72D4E0 / the front end's
    /// 0x641F90), and the CD (`CD_pause` 0x5151F0 / `CD_resume` 0x515240).
    pub fn focus(&mut self, on: bool) {
        self.out.set_paused(!on);
        if let Some(music) = &mut self.music {
            music.focus(on);
        }
    }
}

/// The five construction `.raw` files of the loading screens (0x702270), three copies each (15 voices).
pub const CONSTRUCTION_FILES: [&str; 5] = ["Bulldozer", "Saw", "Hammering", "Excavator", "Jackhammer"];

/// The number of copies of each construction sample (0x702270 loads three of each).
pub const CONSTRUCTION_COPIES: usize = 3;

/// `0x702470`'s timer step for one construction voice: a voice that is not playing draws the C-runtime rand; when
/// `rand & 7 > 2` it plays its sample once at volume `−(rand & 0x1FFF)` cB and pan `(rand & 0x3FFF) − 0x2000`, else
/// it stays silent that step. `Some((volume_cb, pan_cb))` = play it; the draws happen in that order (condition,
/// volume, pan). Ported for the headless test; the game's own loading is instant (see docs/status/audio.md).
pub fn construction_voice(free: bool, rng: &mut CrtRng) -> Option<(i32, i32)> {
    if !free {
        return None;
    }
    if rng.next() & 7 <= 2 {
        return None;
    }
    let volume = -(rng.next() & 0x1FFF);
    let pan = (rng.next() & 0x3FFF) - 0x2000;
    Some((volume, pan))
}

/// One call the music layer made ([`Tracks::Rec`]'s log): the test's view of the MCI player, which needs a device.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackCmd {
    /// `play "<file>"` with the MCI volume (0..1000).
    Play(String, u32),
    SetVolume(u32),
    Pause,
    Resume,
}

/// The music output: the MCI device, or a **recording** one for headless tests (no device, no files needed): every
/// call is logged, and a track plays until [`MusicPlayer::end_track`] (the MCI player polls for its end each frame).
enum Tracks {
    Mci(Music),
    #[cfg(test)]
    Rec { log: std::cell::RefCell<Vec<TrackCmd>>, playing: std::cell::Cell<bool> },
}

impl Tracks {
    fn play(&mut self, path: &std::path::Path, volume: u32) -> Result<(), String> {
        match self {
            Tracks::Mci(m) => m.play(path, volume),
            #[cfg(test)]
            Tracks::Rec { log, playing } => {
                log.borrow_mut().push(TrackCmd::Play(path.display().to_string(), volume));
                playing.set(true);
                Ok(())
            }
        }
    }

    fn set_volume(&mut self, v: u32) {
        match self {
            Tracks::Mci(m) => m.set_volume(v),
            #[cfg(test)]
            Tracks::Rec { log, .. } => log.borrow_mut().push(TrackCmd::SetVolume(v)),
        }
    }

    fn is_playing(&mut self) -> bool {
        match self {
            Tracks::Mci(m) => m.is_playing(),
            #[cfg(test)]
            Tracks::Rec { playing, .. } => playing.get(),
        }
    }

    fn pause(&mut self) {
        match self {
            Tracks::Mci(m) => m.pause(),
            #[cfg(test)]
            Tracks::Rec { log, .. } => log.borrow_mut().push(TrackCmd::Pause),
        }
    }

    fn resume(&mut self) {
        match self {
            Tracks::Mci(m) => m.resume(),
            #[cfg(test)]
            Tracks::Rec { log, .. } => log.borrow_mut().push(TrackCmd::Resume),
        }
    }
}

const SILENT_BYTES: usize = 40 * 417;

/// Only the exact silent MP3 emitted by tools/make_placeholder_pack.py. A real track,
/// even one of the same size, must still go through MCI.
fn placeholder_music(bytes: &[u8]) -> bool {
    bytes.len() == SILENT_BYTES && bytes.chunks_exact(417).all(|frame| {
        frame.starts_with(&[0xff, 0xfb, 0x90, 0]) && frame[4..].iter().all(|&b| b == 0)
    })
}

/// The CD player (`0x7C48AC`, docs/systems/audio.md section 6) on the store release's `Music\N.mp3` files: the music of
/// the main menu, the game and the organiser. It needs no sound device: the original's CD player is its own MCI
/// device, made by `App_init` 0x729EF0 when Advanced Options' "Enable CD" is on, whatever the sound toggle says.
pub struct MusicPlayer {
    music: Tracks,
    /// The music's MCI volume last set (prefs.rs `music_level`).
    level: u32,
    /// The window layer of the last frame (0 city, 1 organiser): a change re-picks the music when the two ambient
    /// settings differ (`UI_enter_organiser` 0x738AA0 / `UI_enter_city` 0x738C50 -> `CD_next_track`).
    layer: u8,
    game: GameDir,
    /// A start was asked for ("Enable CD" on) and the files play.
    started: bool,
    /// Paused by the focus loss ([`MusicPlayer::focus`]): no track change until it plays on.
    paused: Option<Instant>,
    /// The pack's one-second silent tracks need a clock, not a blocking MCI reopen every second.
    silent_tracks: std::collections::HashSet<u32>,
    silent_until: Option<Instant>,
    /// The recording backend: a track plays whether the file exists (tests use a fake install directory).
    recording: bool,
}

impl MusicPlayer {
    /// Independent mode has effects only, even with an older pack containing tracks.
    /// Skip the device, track picker and per-frame polling together.
    pub fn new(g: &GameDir, layer: u8) -> Option<MusicPlayer> {
        (!g.is_independent()).then(|| MusicPlayer {
            music: Tracks::Mci(Music::new()), level: crate::prefs::get().music_level(), layer, game: g.clone(),
            started: false, paused: None, silent_tracks: Default::default(), silent_until: None, recording: false,
        })
    }

    /// A **recording** player ([`Tracks::Rec`]): no MCI device and no files needed; every call is logged
    /// ([`MusicPlayer::recorded`]) and a track plays until [`MusicPlayer::end_track`].
    #[cfg(test)]
    pub fn new_recording(g: &GameDir, layer: u8) -> MusicPlayer {
        let rec = Tracks::Rec { log: std::cell::RefCell::new(Vec::new()), playing: std::cell::Cell::new(false) };
        MusicPlayer {
            music: rec, level: crate::prefs::get().music_level(), layer, game: g.clone(),
            started: false, paused: None, silent_tracks: Default::default(), silent_until: None, recording: true,
        }
    }

    /// The recording player's log ([`Tracks::Rec`]; empty on the MCI one).
    #[cfg(test)]
    pub fn recorded(&self) -> Vec<TrackCmd> {
        match &self.music {
            Tracks::Rec { log, .. } => log.borrow().clone(),
            Tracks::Mci(_) => Vec::new(),
        }
    }

    /// The recorded track has ended (the MCI poll 0x704E10 sees the stop): the next frame's update picks the next.
    #[cfg(test)]
    pub fn end_track(&self) {
        if let Tracks::Rec { playing, .. } = &self.music {
            playing.set(false);
        }
    }

    /// Forget the recorded calls.
    #[cfg(test)]
    pub fn clear_recorded(&self) {
        if let Tracks::Rec { log, .. } = &self.music {
            log.borrow_mut().clear();
        }
    }

    fn play_track(&mut self, track: u32) {
        if !self.silent_tracks.contains(&track) {
            let Some(path) = music_file(&self.game, track) else { return };
            let silent = if self.recording {
                false
            } else {
                let Ok(meta) = path.metadata() else { return };
                if !meta.is_file() {
                    return;
                }
                self.game.has_pack() && meta.len() == SILENT_BYTES as u64
                    && std::fs::read(&path).is_ok_and(|data| placeholder_music(&data))
            };
            if !silent {
                self.silent_until = None;
                if let Err(e) = self.music.play(&path, self.level) {
                    eprintln!("music: {e}");
                }
                return;
            }
            self.silent_tracks.insert(track);
        }
        // A mixed pack can switch from a real track to silence.
        match &mut self.music {
            Tracks::Mci(m) => m.stop(),
            #[cfg(test)]
            Tracks::Rec { .. } => unreachable!(),
        }
        // MPEG-1 Layer III: 40 frames of 1152 samples at 44.1 kHz.
        self.silent_until = Some(Instant::now() + Duration::from_secs_f64(40.0 * 1152.0 / 44100.0));
    }

    fn playing(&mut self) -> bool {
        self.silent_until.map_or_else(|| self.music.is_playing(), |end| Instant::now() < end)
    }

    /// Entering the game (`App_start_game` 0x72BA90 -> 0x515CD0): play the current track. Not with Advanced Options'
    /// "Enable CD" off (`SP_CD` = 0: App_init 0x729EF0 makes the CD player without its device, `+0x40`).
    pub fn start(&mut self) {
        if !crate::prefs::get().advanced[1] {
            return;
        }
        self.started = true;
        let t = crate::prefs::get().music.current_track;
        self.play_track(t);
    }

    /// The main menu (`MainMenu_init` 0x634B20): with a CD player (`DAT_007C001C`) and nothing playing (0x515C30),
    /// `CD_next_track(0)`: the next track for the city layer (an ambient track with Ambient in City on).
    pub fn start_menu(&mut self) {
        if !crate::prefs::get().advanced[1] || self.playing() {
            return;
        }
        self.started = true;
        self.layer = 0;
        self.next(0, false);
    }

    /// `CD_next_track` for `layer` on the music settings of prefs.rs, and play it. The random play's C runtime
    /// `rand` is the calling thread's (crate::crt): the main thread's for the menu (0x634B20), the CD panel (0x704BA0)
    /// and a layer change (0x738AA0 / 0x738C50); winmm's timer thread's for a track's end (`ended`): `CD_play_track`
    /// 0x5155D0 plays without `MCI_NOTIFY`, its window timer (main thread, at the length - 2 s) finds the track
    /// still playing and hands over to `timeSetEvent(100)` (`CD_poll` 0x515830), which sees the stop and calls
    /// 0x704E10 -> `CD_next_track` on that thread.
    fn next(&mut self, layer: u8, ended: bool) {
        let mut m = crate::prefs::get().music;
        let t = if ended { crate::crt::with_timer(|r| next_track(&mut m, layer, r)) } else { crate::crt::with_main(|r| next_track(&mut m, layer, r)) };
        crate::prefs::update(|p| p.music = m);
        self.play_track(t);
    }

    /// The CD volume / mute of prefs.rs as the MCI volume (only when it changed).
    pub fn apply_volume(&mut self) {
        let level = crate::prefs::get().music_level();
        if level != self.level {
            self.level = level;
            self.music.set_volume(level);
        }
    }

    /// The window lost the focus (`App_focus_lost` 0x72DD90: `CD_pause` 0x5151F0 with a CD player) or got it back
    /// (`CD_resume` 0x515240 at the end of 0x72D4E0 in the game, in 0x641F90 in the front end): the track holds its
    /// place meanwhile.
    pub fn focus(&mut self, on: bool) {
        if on == self.paused.is_none() {
            return;
        }
        if on {
            if let (Some(start), Some(end)) = (self.paused.take(), &mut self.silent_until) {
                *end += start.elapsed();
            }
            self.music.resume();
        } else {
            self.paused = Some(Instant::now());
            self.music.pause();
        }
    }

    /// The CD panel changed the play mode or the track (0x704BA0 -> `CD_next_track(1)`): the next track for the
    /// organiser now.
    pub fn restart(&mut self) {
        if self.started {
            self.next(1, false);
        }
    }

    /// Once per frame: the volume; entering / leaving the organiser with different ambient settings for the city and
    /// the organiser re-picks the music (0x738AA0 / 0x738C50); when the track has ended, the next one for `layer` (0
    /// the city or the main menu, 1 the organiser; 0x704E10 with `Window_current_layer`).
    pub fn update(&mut self, layer: u8) {
        if self.paused.is_some() {
            return;
        }
        self.apply_volume();
        let m = crate::prefs::get().music;
        let entered = std::mem::replace(&mut self.layer, layer) != layer;
        if self.started && entered && m.game_ambient != m.interface_ambient {
            self.next(layer, false);
        } else if self.started && !self.playing() {
            self.next(layer, true);
            if !self.playing() {
                self.started = false; // no music files: stop asking
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequential_and_repeat_and_ambient() {
        let mut s = MusicSettings::default();
        let mut r = CrtRng::default();
        let seq: Vec<u32> = (0..6).map(|_| next_track(&mut s, 0, &mut r)).collect();
        assert_eq!(seq, [3, 4, 5, 2, 3, 4]);
        s.repeat_play = true;
        s.repeat_track = 5;
        assert_eq!(next_track(&mut s, 1, &mut r), 5);
        s.game_ambient = true;
        let amb: Vec<u32> = (0..3).map(|_| next_track(&mut s, 0, &mut r)).collect();
        assert_eq!(amb, [6, 7, 6]);
        // organiser layer: not ambient, repeat play
        assert_eq!(next_track(&mut s, 1, &mut r), 5);
        assert_eq!(r, CrtRng::default());
    }

    #[test]
    fn random_play_never_repeats_the_current_track() {
        let mut s = MusicSettings { random_play: true, ..MusicSettings::default() };
        let mut r = CrtRng::default();
        let mut prev = s.current_track;
        let picks: Vec<u32> = (0..40)
            .map(|_| {
                let t = next_track(&mut s, 0, &mut r);
                assert!((2..=5).contains(&t) && t != prev);
                prev = t;
                t
            })
            .collect();
        // CRT rand from 1: 41 & 7 = 1 → track 3 (a draw of 0 would be track 2 = the current one: drawn again)
        assert_eq!(picks[..3], [3, 5, 3]); // 18467 & 7 = 3 → 5; 6334, 26500 give 6, 4 (> 3, redrawn); 19169 → 1 → 3
        assert!((2..=5).all(|t| picks.contains(&t)));
    }

    #[test]
    fn doppler_frequency_matches_original_clamp_and_first_update() {
        assert_eq!(doppler_frequency(8, 0, 1000), 22_050);
        assert_eq!(doppler_frequency(8, 100, 200), 22_069);
        assert_eq!(doppler_frequency(8, 200, 100), 22_040);
        assert_eq!(doppler_frequency(255, 1, 10_000), 22_050 + ((400 * 10_000) >> 12));
        assert_eq!(doppler_frequency(255, 10_000, 0), 22_050);
    }

    /// Golden values: 0x6AA240 run in the emulator on fabricated objects (tools/audio_cases/positional.txt,
    /// EmuCases.java): (inputs) → (screen x, screen y, distance, pan offset, loudness or not heard).
    #[test]
    fn positional_matches_the_original() {
        #[rustfmt::skip]
        let cases: [((i32, i32, i32, i32, u8, i32, i32, u16, i32, i32), (i32, i16, Option<u16>)); 10] = [
            ((1000, 1000, 1500, -200, 0, 800, 575, 2000, 1070, 535), (168, -100, Some(2000))),
            ((1000, 1000, 1700, -100, 0, 800, 575, 2000, 1070, 535), (255, 100, Some(2000))),
            ((1000, 1000, 1100, -300, 0, 800, 575, 2000, 1070, 535), (501, -500, Some(2000))),
            ((1000, 1000, 2400, -200, 0, 800, 575, 2000, 1070, 535), (811, 800, Some(969))),
            ((3000, 500, 3100, 900, 0, 640, 455, 4999, 10700, 5350), (2426, -80, Some(4999))),
            ((500, 3000, 3100, -1500, 0, 640, 455, 4000, 1070, 535), (2476, -80, None)),
            ((1000, 1000, -1400, 100, 1, 800, 575, 2000, 1070, 535), (3814, 3800, None)),
            ((1000, 1200, -1900, 500, 1, 800, 575, 2500, 1070, 535), (4500, 4500, None)),
            ((2000, 800, -2600, 700, 1, 1024, 743, 3000, 1070, 535), (5963, 5912, None)),
            ((1000, 1000, 1000, 0, 0, 800, 575, 2000, 1070, 535), (687, -600, Some(1438))),
        ];
        for ((x, y, cx, cy, v, w, h, l, mx, f), (dist, pan, loud)) in cases {
            let got = positional(x, y, cx, cy, v, w, h, l, mx, f);
            assert_eq!(got.map(|g| g.loudness), loud, "{x},{y} cam {cx},{cy}");
            if let Some(g) = got {
                assert_eq!((g.distance, g.pan_offset), (dist, pan));
            }
        }
    }

    fn ev(x: i32, ph: [(u8, u8); 3]) -> sim::tick::sounds::SpeechEvent {
        sim::tick::sounds::SpeechEvent { x, y: 7, phrases: ph.map(|(id, female)| sim::tick::sounds::Phrase { id, female }) }
    }

    #[test]
    fn independent_has_no_menu_or_game_player() {
        let root = std::env::temp_dir().join("absent-music-pack");
        let g = GameDir::without_executable(&root).with_pack(&root, true).with_independent(vec![]);
        for layer in [0, 1] {
            assert!(MusicPlayer::new(&g, layer).is_none());
        }
    }

    #[test]
    fn placeholder_tracks_keep_time_without_reopening_music() {
        let mut frame = [0; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
        let mut bytes = frame.repeat(40);
        assert!(placeholder_music(&bytes));
        assert!(!placeholder_music(&bytes[417..]));
        bytes[416] = 1;
        assert!(!placeholder_music(&bytes));
        bytes[416] = 0;

        let root = std::env::temp_dir().join(format!("silent-track-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dir = root.join("Music");
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("1.mp3");
        std::fs::write(&path, bytes).unwrap();
        let g = GameDir::new(&root).with_pack(&root, true);
        let mut player = MusicPlayer::new(&g, 0).unwrap();
        player.play_track(2);
        let end = player.silent_until.unwrap();
        assert!(player.playing());
        player.focus(false);
        player.paused = Some(Instant::now() - Duration::from_secs(2));
        player.focus(true);
        assert!(player.silent_until.unwrap() >= end + Duration::from_secs(2));
        player.silent_until = Some(Instant::now());
        assert!(!player.playing());
        std::fs::remove_file(path).unwrap();
        player.play_track(2);
        assert!(player.playing(), "a repeat uses the cached track");
        std::fs::remove_dir(dir).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn generated_sound_pack_opens_without_installed_sound() {
        let Some(pack) = std::env::var_os("OPENGOC_TEST_SOUND_PACK") else { return };
        let root = std::env::temp_dir().join(format!("opengoc-sound-pack-test-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Data")).unwrap();
        std::fs::write(root.join("Data/Log.dat"), vec![0u8; 10000]).unwrap();
        let game = GameDir::new(&root).with_pack(pack, true);
        let audio = Audio::open_recording(&game).expect("sound pack should open without installed sound");
        assert!(audio.test.is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Run against make_art_pack.py --sound plus make_data_pack.py,
    /// with no installed assets or device.
    #[test]
    #[ignore = "set OPENGOC_TEST_FULL_SOUND_PACK to a generated sound pack"]
    fn strict_synthesized_pack_plays() {
        let pack = std::path::PathBuf::from(std::env::var_os("OPENGOC_TEST_FULL_SOUND_PACK").expect("sound pack"));
        let absent = pack.join("no-install-here");
        assert!(!absent.exists());
        let strict = GameDir::without_executable(absent).with_pack(&pack, true);
        let mut a = Audio::open_recording(&strict).unwrap();
        let g = strict.with_independent(vec![]);
        g.check_independent().unwrap();
        a.click();
        a.not_valid();
        a.incoming_message();
        a.test_sound(true);
        assert_eq!(a.recorded().iter().map(|p| p.sound.clone()).collect::<Vec<_>>(),
                   [Sound::Click, Sound::NotValid, Sound::Incoming, Sound::Test]);
        assert!(a.recorded().last().unwrap().looping);
        for name in CONSTRUCTION_FILES {
            let bytes = g.read_cat(formats::AssetCategory::Sound, &format!("Sound/{name}.raw")).unwrap();
            assert!(bytes.iter().any(|&v| v != 0));
        }
        let (bank, samples) = a.bank.clone().expect("generated bank");
        assert_eq!(samples.len(), 75);
        let unused = [0x0f, 0x13, 0x14, 0x1b, 0x26, 0x2f, 0x3b, 0x3f, 0x49];
        for (i, sample) in samples.iter().enumerate() {
            if unused.contains(&i) {
                continue;
            }
            let s = &bank.samples[i];
            let voice = crate::ambient::Voice {
                key: crate::ambient::Key::Queued(i as u64), sample: i, prio: s.priority(),
                loudness: s.loudness() as u16, pan: 0, looping: s.looping(), start: true,
                frequency_hz: formats::sound::SAMPLE_RATE,
            };
            a.apply_voices(&[voice], &samples);
            let plays = a.recorded();
            let p = plays.last().unwrap();
            assert_eq!(p.sound, Sound::Sample(i));
            assert_eq!(p.looping, s.looping());
            let mut mixer = platform::audio::Mixer::new();
            mixer.play(sample, p.volume_cb, p.pan_cb, p.looping);
            let mut out = vec![0; sample.samples.len()*2];
            mixer.mix(&mut out);
            assert!(out.iter().any(|&v| v != 0), "silent slot {i:x}");
        }
        // Also take a real request through the scan, not just the bank reader.
        let mut session = crate::session::Session::new_game(&g, "Harbour.dat").unwrap();
        session.world.sound_on = true;
        sim::tick::sounds::queue_sample(&mut session.world, 240, 240, 0x27, 0);
        let (sx, sy) = crate::street::StreetView::scroll_for(240, 240, 792, 551, false);
        let view = crate::street::StreetView { sx, sy, w: 792, h: 551, flip: false };
        let mut independent = Audio::open_recording(&g).unwrap();
        independent.street_ambient(&session.world, &view, &session.world.sound_events);
        assert!(independent.recorded().iter().any(|p| p.sound == Sound::Sample(0x27) && p.volume_cb > -10000));
        assert!(independent.music.is_none());
    }

    #[test]
    #[ignore = "set OPENGOC_TEST_ART_SOUND_PACK to a normal generated art pack with music"]
    fn normal_art_pack_plays_music() {
        let pack = PathBuf::from(std::env::var_os("OPENGOC_TEST_ART_SOUND_PACK").unwrap());
        let g = GameDir::without_executable(pack.join("absent")).with_pack(&pack, false);
        assert!(MusicPlayer::new(&g, 0).is_some());
        let mut music = MusicPlayer::new_recording(&g, 0);
        for track in 2..=7 {
            let path = music_file(&g, track).unwrap();
            assert!(path.starts_with(&pack));
            let bytes = std::fs::read(&path).unwrap();
            assert!(bytes.len() > SILENT_BYTES && !placeholder_music(&bytes));
            music.play_track(track);
            assert!(matches!(music.recorded().last(), Some(TrackCmd::Play(p, _)) if *p == path.display().to_string()));
        }
    }

    /// The slot logic of `Speech_say` / `Speech_tick` (0x6ABEA0 / 0x6AC400).
    #[test]
    fn speech_slots_play_in_order() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        let mut s = Speech::default();
        s.say(&ev(100, [(0xD, 0), (0x31, 1), (0, 0)]));
        assert_eq!(s.slots, [Some(("Offer", false)), Some((formats::tables::ui_text::exe(0x7BB95C), true)), None]);
        assert_eq!(s.pos, (100, 7));
        // first phrase in earshot: plays; a new request while it plays is dropped
        assert_eq!(s.tick(false, |_| 534), SpeechStep::Play("Offer", false));
        s.say(&ev(5, [(0x46, 0), (0, 0), (0, 0)]));
        assert_eq!(s.tick(false, |_| 0), SpeechStep::Nothing);
        // finished: freed (one step), then the second (no distance test)
        assert_eq!(s.tick(true, |_| 0), SpeechStep::Nothing);
        assert_eq!(s.slots[0], None);
        assert_eq!(s.tick(true, |_| panic!("only the first phrase is placed")), SpeechStep::Play(formats::tables::ui_text::exe(0x7BB95C), true));
        assert_eq!(s.tick(true, |_| 0), SpeechStep::Nothing);
        assert_eq!((s.slots, s.playing), ([None; 3], false));
        // out of earshot (535 px): all three dropped
        s.say(&ev(1, [(0x19, 0), (0x38, 1), (0x10, 0)]));
        assert_eq!(s.tick(true, |_| SPEECH_HEARD), SpeechStep::Nothing);
        assert_eq!(s.slots, [None; 3]);
        // between two phrases (none playing) a new request fills the free slots only
        s.say(&ev(1, [(0xD, 0), (0x3F, 1), (0, 0)]));
        s.tick(true, |_| 0);
        s.tick(true, |_| 0);
        s.say(&ev(2, [(0xB, 0), (0x13, 0), (0x14, 0)]));
        assert_eq!(s.slots, [Some(("Raid1", false)), Some((formats::tables::ui_text::exe(0x7BB9EC), true)), Some(("GetLoaded", false))]);
        assert_eq!(s.pos, (2, 7));
    }

    /// Every phrase has its file in both voices except where the install lacks one (skipped without the install).
    #[test]
    fn speech_files_exist() {
        let g = GameDir::new(std::path::PathBuf::from(""));
        if !g.exists("Samples/Male/Freeze.wav") {
            return;
        }
        let missing: Vec<u8> = (2..=0x4Bu8).filter(|&id| !g.exists(&format!("Samples/Male/{}.wav", sim::tick::sounds::phrase_name(id).unwrap()))).collect();
        assert!(missing.is_empty(), "male phrases without a file: {missing:x?}");
        let pcm = wav_pcm(&g.read("Samples/Male/Freeze.wav").unwrap()).unwrap();
        assert_eq!(pcm.rate, 22_050);
    }

    /// The construction noises of the loading screens (0x702270 / 0x702470): a voice that is not playing draws the
    /// CRT `rand`; `rand & 7 > 2` plays it once at `−(rand & 0x1FFF)` cB and pan `(rand & 0x3FFF) − 0x2000`, else it
    /// stays silent. A voice that is playing draws nothing. Golden sequence from the CRT generator's start (41):
    /// 41 & 7 = 1 → silent; 18467 & 7 = 3 → play, volume −(6334 & 0x1FFF) = −6334, pan (26500 & 0x3FFF) − 0x2000.
    #[test]
    fn construction_noises_follow_the_timer_rule() {
        let mut rng = CrtRng::default();
        assert_eq!(construction_voice(false, &mut rng), None, "a playing voice: no draw");
        assert_eq!(rng, CrtRng::default());
        assert_eq!(construction_voice(true, &mut rng), None, "41 & 7 = 1: silent this step");
        assert_eq!(construction_voice(true, &mut rng), Some((-(6334 & 0x1FFF), (26500 & 0x3FFF) - 0x2000)));
        // 15 voices, each step at most one play; the drawn values stay in the decoded ranges
        let mut rng = CrtRng::default();
        let mut plays = 0;
        for _ in 0..15 {
            if let Some((v, p)) = construction_voice(true, &mut rng) {
                plays += 1;
                assert!((-0x1FFF..=0).contains(&v) && (-0x2000..=0x1FFF).contains(&p));
            }
        }
        assert!(plays > 0 && plays < 15, "{plays} plays of 15 steps");
        assert_eq!(CONSTRUCTION_FILES.len() * CONSTRUCTION_COPIES, 15);
    }

    /// The music player's screen-change rules on the recording backend (no MCI device, no files): the game start
    /// plays `CurrentTrack` (track 2 → `Music/1.mp3`); entering the organiser re-picks only when the two ambient
    /// settings differ (0x738AA0); a track's end picks the next for the layer (0x704E10); the focus pauses / resumes
    /// (0x5151F0 / 0x515240) and a pause holds the track; "Enable CD" off plays nothing (SP_CD = 0).
    #[test]
    fn music_screen_changes_on_the_recording_backend() {
        let g = GameDir::new(std::path::PathBuf::from("C:/fake-install"));
        let old = crate::prefs::get();
        // game start: the current track (2), layer city
        crate::prefs::update(|p| {
            p.advanced[1] = true;
            p.music = MusicSettings::default();
        });
        let mut m = MusicPlayer::new_recording(&g, 0);
        m.start();
        assert_eq!(m.recorded(), [TrackCmd::Play(music_file(&g, 2).unwrap().display().to_string(), crate::prefs::get().music_level())]);
        // both ambient settings off: entering the organiser keeps the track (0x738AA0 re-picks only when they differ)
        m.clear_recorded();
        m.update(1);
        assert!(m.recorded().is_empty(), "no re-pick: {:?}", m.recorded());
        // the track has not ended and the layer is now the organiser: nothing plays either
        // GameAmbient on, InterfaceAmbient off: leaving the organiser (1 -> 0) picks the city's ambient track
        // (6 -> Music/5.mp3) and entering it (0 -> 1) picks the next for the organiser layer
        crate::prefs::update(|p| p.music.game_ambient = true);
        m.clear_recorded();
        m.update(0);
        m.update(1);
        let plays: Vec<String> = m.recorded().into_iter().filter_map(|c| match c { TrackCmd::Play(f, _) => Some(f), _ => None }).collect();
        assert_eq!(plays.len(), 2, "leaving and entering re-pick: {plays:?}");
        assert!(plays[0].ends_with(&format!("Music{}5.mp3", std::path::MAIN_SEPARATOR)), "the city's ambient track 6: {plays:?}");
        // a track's end picks the next one (city layer: 3, 4, 5, 2 …)
        m.clear_recorded();
        m.end_track();
        m.update(0);
        let end: Vec<String> = m.recorded().into_iter().filter_map(|c| match c { TrackCmd::Play(f, _) => Some(f), _ => None }).collect();
        assert_eq!(end.len(), 1, "{end:?}");
        // the focus pauses and resumes (no track change while paused)
        m.clear_recorded();
        m.focus(false);
        m.end_track();
        m.update(0);
        m.focus(true);
        assert_eq!(m.recorded(), [TrackCmd::Pause, TrackCmd::Resume], "paused: no next track");
        // Enable CD off: nothing plays (App_init 0x729EF0 makes the player without its device)
        crate::prefs::update(|p| p.advanced[1] = false);
        let mut off = MusicPlayer::new_recording(&g, 0);
        off.start();
        off.update(0);
        assert!(off.recorded().is_empty());
        crate::prefs::update(|p| *p = old);
    }

    fn game() -> Option<GameDir> {
        let g = GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]).ok()?;
        g.has_executable().then_some(g)
    }

    /// The recording backend: no device, every play call logged with its sound id and parameters. The interface
    /// sounds of `Sound_init` 0x6A57B0 at loudness 2000 (`Log[2000]` = -1432 cB), centre pan; NotValid is one
    /// DirectSound buffer (`Snd_play` = `Play` without a rewind, 0x40217B): a second press while it plays does
    /// nothing, a press after it ended starts it again.
    #[test]
    fn interface_sounds_record_in_order_and_not_valid_does_not_restart() {
        let Some(g) = game() else { return };
        let mut a = Audio::open_recording(&g).unwrap();
        a.click();
        a.incoming_message();
        a.not_valid();
        a.not_valid();
        assert_eq!(a.recorded().iter().map(|p| p.sound.clone()).collect::<Vec<_>>(), [Sound::Click, Sound::Incoming, Sound::NotValid]);
        let p = &a.recorded()[0];
        assert_eq!((p.volume_cb, p.pan_cb, p.looping), (a.ui_cb, 0, false), "Log[2000] and centre");
        assert_eq!(a.ui_cb, -1432, "Log[2000] (Data/Log.dat)");
        // the voice ended: the next NotValid plays again
        a.end_voices();
        a.not_valid();
        assert_eq!(a.recorded().len(), 4);
        assert_eq!(a.recorded()[3].sound, Sound::NotValid);
        // the Volume panel's Test button (0x5EBCF0 zone 0x8B): full volume, centre, looping
        a.clear_recorded();
        a.test_sound(true);
        a.test_sound(false);
        let rec = a.recorded();
        assert_eq!(rec.iter().map(|p| (p.sound.clone(), p.looping)).collect::<Vec<_>>(), [(Sound::Test, true)]);
        assert_eq!((rec[0].volume_cb, rec[0].pan_cb), (0, 0));
    }

    /// The street view's one-shot requests (`Sound_play_kind` 0x6ABCA0 kinds 3 / 6, `Sound_bomb` 0x6ABBE0 sample
    /// 0x4A, `Sound_fire` 0x6ABC40 sample 0x2E) on a quiet corner of the seed save: the ids the scan started, the
    /// kinds' loudness (the sample's own - 1000) and the request's own; a second frame keeps the voices (no new
    /// play).
    #[test]
    fn one_shot_requests_play_their_decoded_sample_ids() {
        let Some(g) = game() else { return };
        let Some(mut s) = crate::testdata::session(&g, "Week 10.012") else { return };
        s.world.sound_on = true;
        s.world.sound_events.clear();
        // a quiet corner (the scan window has no vehicles / people there)
        let (tx, ty) = (2, 2);
        let (x, y) = (tx * 0x60 + 0x30, ty * 0x60 + 0x30);
        sim::tick::sounds::play_kind(&mut s.world, x, y, 3);
        sim::tick::sounds::play_kind(&mut s.world, x, y, 6);
        sim::tick::sounds::queue_sample(&mut s.world, x, y, 0x4A, 0);
        sim::tick::sounds::queue_sample(&mut s.world, x, y, 0x2E, 10_000);
        let (sx, sy) = crate::street::StreetView::scroll_for(x, y, 792, 551, false);
        let view = crate::street::StreetView { sx, sy, w: 792, h: 551, flip: false };
        let mut a = Audio::open_recording(&g).unwrap();
        a.street_ambient(&s.world, &view, &s.world.sound_events);
        let rec = a.recorded();
        let ids: Vec<usize> = rec.iter().filter_map(|p| match p.sound { Sound::Sample(i) => Some(i), _ => None }).collect();
        // the ids of the four requests (kind 3 is 0x40 / 0x30 by the CRT draw, which the save's state moves; kind 6
        // is 0x2D; the bomb 0x4A and the fire 0x2E), sorted by priority then loudness (0x6A78C0): the bomb and the
        // fire carry their own loudness and outrank the kinds' sample loudness - 1000
        assert_eq!(ids.len(), 4, "{ids:x?}");
        assert!(ids.iter().any(|&i| i == 0x30 || i == 0x40), "kind 3: a gunshot {ids:x?}");
        assert!(ids.contains(&0x2D), "kind 6: a person killed");
        assert!(ids.contains(&0x4A) && ids.contains(&0x2E), "the bomb and the fire");
        assert_eq!(&ids[..2].iter().copied().collect::<std::collections::HashSet<_>>(), &[0x4A, 0x2E].into_iter().collect(), "the loud requests first: {ids:x?}");
        // a kind's loudness is the sample's own - 1000 (0x6ABCA0), at the view centre without fade
        let bank = &a.bank.as_ref().expect("Sound.dat").0;
        let want = a.log.centibels(bank.samples[0x2D].loudness() as i32 - 1000);
        let kill = rec.iter().find(|p| p.sound == Sound::Sample(0x2D)).expect("the kill");
        assert_eq!(kill.volume_cb, want, "kind 6's loudness: the sample's minus 1000");
        assert!(kill.volume_cb < 0 && kill.volume_cb > -10000);
        // a second frame with no new events: the records keep their voices (0x6A86A0), nothing plays again
        a.street_ambient(&s.world, &view, &[]);
        assert_eq!(a.recorded().len(), rec.len(), "no restart while the voices play");
        // the fire's 10-s time keeps it queued (the request plays on, the others are done)
        // the requests wait for their voices (they free only once `done`); the fire carries its 10-s time (+0x24)
        let fire = a.scan.queued().iter().find(|q| q.sample == 0x2E).expect("the fire request");
        assert!(fire.end_ms.is_some(), "Sound_fire's time (+0x24)");
        let bomb = a.scan.queued().iter().find(|q| q.sample == 0x4A).expect("the bomb request");
        assert!(bomb.end_ms.is_none(), "Sound_bomb 0x6ABBE0 passes no time");
    }

    /// A speech request (`Speech_say` 0x6ABEA0): the phrase file of the install (`Samples\Male\Offer.wav`),
    /// full volume and centre, once per phrase.
    #[test]
    fn speech_records_the_phrase_file() {
        let Some(g) = game() else { return };
        let mut a = Audio::open_recording(&g).unwrap();
        let view = crate::street::StreetView { sx: 0, sy: 0, w: 792, h: 551, flip: false };
        let e = ev(400, [(0xD, 0), (0, 0), (0, 0)]);
        a.speech(std::slice::from_ref(&e), &view);
        let rec = a.recorded();
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].sound, Sound::Wav("Samples/Male/Offer.wav".to_string()));
        assert_eq!((rec[0].volume_cb, rec[0].pan_cb, rec[0].looping), (0, 0, false));
        // a phrase out of earshot (535 px from the screen centre) is dropped without a play
        a.end_voices();
        a.clear_recorded();
        let far = ev(0, [(0xD, 0), (0, 0), (0, 0)]);
        a.speech(std::slice::from_ref(&far), &crate::street::StreetView { sx: -100_000, sy: -100_000, w: 792, h: 551, flip: false });
        assert!(a.recorded().is_empty());
    }

    #[test]
    fn isqrt_rounds_down() {
        assert_eq!(isqrt_dist(100, -135, 0, 0), 168);
        assert_eq!(isqrt_dist(3, 4, 0, 0), 5);
        assert_eq!(isqrt_dist(0, 0, 0, 2), 2);
        assert_eq!(isqrt_dist(46340, 0, 0, 0), 46340);
        // a squared sum of 2^32 or more: the low 32 bits (0x6AA60E)
        assert_eq!(isqrt_dist(70000, 0, 0, 0), (70000u64 * 70000 - (1u64 << 32)) as i32);
        assert_eq!(isqrt_dist(1, 0, 0, 0), 1);
        assert_eq!(isqrt_dist(0, 0, 0, 0), 0);
    }
    /// Opens the real device and MCI (silently: zero samples, music volume 0). `cargo test -p game -- --ignored`
    #[test]
    #[ignore]
    fn device_smoke() {
        let g = GameDir::locate(&[]).unwrap();
        let out = AudioOut::open().unwrap();
        let silent = Pcm { samples: vec![0i16; 2205].into(), rate: 22_050 };
        let id = out.mixer().play(&silent, 0, 0, false);
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(!out.mixer().is_playing(id), "the device thread mixes");
        let loop_id = out.mixer().play(&silent, 0, 0, true);
        out.mixer().paused = true;
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert!(out.mixer().is_playing(loop_id));
        out.mixer().paused = false;
        out.mixer().stop(loop_id);
        assert!(!out.mixer().is_playing(loop_id));
        let mut m = Music::new();
        for _ in 0..3 {
            m.play(&music_file(&g, 8).unwrap(), 0).unwrap(); // 7.mp3, 12 s, silent
            assert!(m.is_playing());
            m.pause();
            assert!(!m.is_playing());
            m.resume();
            assert!(m.is_playing());
            m.stop();
            assert!(!m.is_playing());
        }
        eprintln!("device smoke: one-shot, looping sound pause/stop, and three silent music start/pause/resume/stop cycles passed");
    }
}
