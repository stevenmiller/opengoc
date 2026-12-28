// SPDX-License-Identifier: GPL-3.0-or-later
//! Sound output without crates: a software mixer ([`Mixer`], pure, testable) and, on Windows, a `waveOut`
//! device thread that feeds it to the speakers ([`AudioOut`]) plus MCI playback of the music files ([`Music`]).
//!
//! The original game uses DirectSound buffers (one per sample copy) with volume and pan in DirectSound units:
//! hundredths of a decibel, `0` = full, `-10000` = silent; pan `-10000` (left only) .. `10000` (right only).
//! [`Mixer::play`] takes the same units so the game layer can pass the original's numbers through
//! (docs/systems/audio.md). All game sounds are 16-bit mono 22 050 Hz; the mixer outputs 16-bit stereo at that
//! rate, resampling voices of other rates by stepping (nearest sample).

use std::sync::Arc;

/// Output rate of the mixer (= the rate of every sound the game ships).
pub const MIX_RATE: u32 = 22_050;

/// A sound ready to mix: mono 16-bit samples and their rate.
#[derive(Clone, Debug)]
pub struct Pcm {
    pub samples: Arc<[i16]>,
    pub rate: u32,
}

impl Pcm {
    /// From little-endian 16-bit bytes (the `.raw` / Sound.dat / WAV data).
    pub fn from_le_bytes(bytes: &[u8], rate: u32) -> Pcm {
        let samples: Vec<i16> = bytes.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect();
        Pcm { samples: samples.into(), rate }
    }
    pub fn duration_ms(&self) -> u64 {
        self.samples.len() as u64 * 1000 / self.rate.max(1) as u64
    }
}

/// DirectSound volume (hundredths of a dB, ≤ 0) → linear gain.
pub fn centibels_to_gain(cb: i32) -> f32 {
    if cb <= -10000 {
        0.0
    } else {
        10f32.powf(cb.min(0) as f32 / 2000.0)
    }
}

/// Left / right gains for a DirectSound volume and pan (pan > 0 attenuates the left channel by `pan`
/// hundredths of a dB, pan < 0 the right one).
pub fn stereo_gains(volume_cb: i32, pan_cb: i32) -> (f32, f32) {
    let g = centibels_to_gain(volume_cb);
    let pan = pan_cb.clamp(-10000, 10000);
    let l = if pan > 0 { centibels_to_gain(-pan) } else { 1.0 };
    let r = if pan < 0 { centibels_to_gain(pan) } else { 1.0 };
    (g * l, g * r)
}

/// Handle of a playing voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VoiceId(pub u64);

struct Voice {
    id: VoiceId,
    pcm: Pcm,
    /// Position in 32.32 fixed point source samples.
    pos: u64,
    step: u64,
    gains: (f32, f32),
    looping: bool,
}

/// Software mixer: any number of voices, each with volume / pan / looping.
pub struct Mixer {
    voices: Vec<Voice>,
    next: u64,
    /// Master gain (1.0 = as the original; 0 = muted).
    pub master: f32,
    /// Every voice held where it is (silence, nothing advances): the sound manager's suspend 0x732F50 stops the
    /// playing DirectSound buffers when the window loses the focus and 0x7329B0 plays them on from there.
    pub paused: bool,
}

impl Default for Mixer {
    fn default() -> Self {
        Mixer { voices: Vec::new(), next: 1, master: 1.0, paused: false }
    }
}

impl Mixer {
    pub fn new() -> Mixer {
        Mixer::default()
    }

    /// Starts a voice. `volume_cb` / `pan_cb` in DirectSound units (see the module doc).
    pub fn play(&mut self, pcm: &Pcm, volume_cb: i32, pan_cb: i32, looping: bool) -> VoiceId {
        let id = VoiceId(self.next);
        self.next += 1;
        let step = ((pcm.rate as u64) << 32) / MIX_RATE as u64;
        self.voices.push(Voice { id, pcm: pcm.clone(), pos: 0, step, gains: stereo_gains(volume_cb, pan_cb), looping });
        id
    }

    pub fn set(&mut self, id: VoiceId, volume_cb: i32, pan_cb: i32) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.gains = stereo_gains(volume_cb, pan_cb);
        }
    }

    /// Change a playing voice's playback frequency without restarting it (DirectSound `SetFrequency`).
    pub fn set_frequency(&mut self, id: VoiceId, frequency_hz: u32) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.step = ((frequency_hz as u64) << 32) / MIX_RATE as u64;
        }
    }

    pub fn stop(&mut self, id: VoiceId) {
        self.voices.retain(|v| v.id != id);
    }

    pub fn stop_all(&mut self) {
        self.voices.clear();
    }

    pub fn is_playing(&self, id: VoiceId) -> bool {
        self.voices.iter().any(|v| v.id == id)
    }

    pub fn voices(&self) -> usize {
        self.voices.len()
    }

    /// Mixes the next `out.len() / 2` stereo frames (interleaved L, R) and advances every voice; finished
    /// one-shot voices are removed.
    pub fn mix(&mut self, out: &mut [i16]) {
        if self.paused {
            out.fill(0);
            return;
        }
        let frames = out.len() / 2;
        let mut acc = vec![0f32; frames * 2];
        for v in &mut self.voices {
            let n = v.pcm.samples.len() as u64;
            if n == 0 {
                v.looping = false;
                v.pos = u64::MAX;
                continue;
            }
            for f in 0..frames {
                let mut i = v.pos >> 32;
                if i >= n {
                    if !v.looping {
                        break;
                    }
                    v.pos %= n << 32;
                    i = v.pos >> 32;
                }
                let s = v.pcm.samples[i as usize] as f32;
                acc[2 * f] += s * v.gains.0;
                acc[2 * f + 1] += s * v.gains.1;
                v.pos += v.step;
            }
        }
        self.voices.retain(|v| v.looping || (v.pos >> 32) < v.pcm.samples.len() as u64);
        for (o, a) in out.iter_mut().zip(acc) {
            *o = (a * self.master).clamp(-32768.0, 32767.0) as i16;
        }
    }
}

#[cfg(windows)]
pub use device::{AudioOut, Music};
#[cfg(unix)]
#[cfg_attr(target_os = "macos", path = "audio/macos_device.rs")]
mod unix_device;
#[cfg(unix)]
pub use unix_device::{AudioOut, Music};

#[cfg(windows)]
mod device {
    #![allow(clippy::upper_case_acronyms)]
    use super::{Mixer, MIX_RATE};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex, MutexGuard};
    use std::thread::JoinHandle;

    type HANDLE = *mut c_void;

    #[repr(C)]
    struct WAVEFORMATEX {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WAVEHDR {
        data: *mut i8,
        buffer_length: u32,
        bytes_recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut WAVEHDR,
        reserved: usize,
    }

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const CALLBACK_EVENT: u32 = 0x0005_0000;
    const WHDR_DONE: u32 = 1;

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(h: *mut HANDLE, dev: u32, fmt: *const WAVEFORMATEX, cb: usize, inst: usize, flags: u32) -> u32;
        fn waveOutPrepareHeader(h: HANDLE, hdr: *mut WAVEHDR, size: u32) -> u32;
        fn waveOutUnprepareHeader(h: HANDLE, hdr: *mut WAVEHDR, size: u32) -> u32;
        fn waveOutWrite(h: HANDLE, hdr: *mut WAVEHDR, size: u32) -> u32;
        fn waveOutReset(h: HANDLE) -> u32;
        fn waveOutClose(h: HANDLE) -> u32;
        fn mciSendStringW(cmd: *const u16, ret: *mut u16, ret_len: u32, hwnd: HANDLE) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(attrs: *mut c_void, manual: i32, initial: i32, name: *const u16) -> HANDLE;
        fn WaitForSingleObject(h: HANDLE, ms: u32) -> u32;
        fn CloseHandle(h: HANDLE) -> i32;
    }

    /// Frames per buffer (≈ 23 ms) and number of buffers queued at the device (≈ 93 ms of latency).
    const FRAMES: usize = 512;
    const BUFFERS: usize = 4;

    /// The open sound device: a thread that mixes [`Mixer`] into `waveOut` buffers. Dropping it stops the
    /// thread and closes the device.
    pub struct AudioOut {
        mixer: Arc<Mutex<Mixer>>,
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl AudioOut {
        /// Opens the default output device (16-bit stereo, 22 050 Hz).
        pub fn open() -> Result<AudioOut, String> {
            let mixer = Arc::new(Mutex::new(Mixer::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let (tx, rx) = mpsc::channel();
            let (m, s) = (mixer.clone(), stop.clone());
            let thread = std::thread::Builder::new()
                .name("audio".into())
                .spawn(move || run(m, s, tx))
                .map_err(|e| format!("audio thread: {e}"))?;
            match rx.recv() {
                Ok(Ok(())) => Ok(AudioOut { mixer, stop, thread: Some(thread) }),
                Ok(Err(e)) => {
                    let _ = thread.join();
                    Err(e)
                }
                Err(_) => Err("audio thread ended".into()),
            }
        }

        /// The mixer (locked; keep the guard short, the device thread waits for it).
        pub fn mixer(&self) -> MutexGuard<'_, Mixer> {
            self.mixer.lock().unwrap_or_else(|e| e.into_inner())
        }
    }

    impl Drop for AudioOut {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    fn run(mixer: Arc<Mutex<Mixer>>, stop: Arc<AtomicBool>, ready: mpsc::Sender<Result<(), String>>) {
        // SAFETY: plain winmm / kernel32 calls; the buffers and headers live (boxed, unmoved) until after
        // waveOutReset + unprepare below.
        unsafe {
            let event = CreateEventW(std::ptr::null_mut(), 0, 0, std::ptr::null());
            if event.is_null() {
                let _ = ready.send(Err("CreateEvent failed".into()));
                return;
            }
            let fmt = WAVEFORMATEX {
                format_tag: 1,
                channels: 2,
                samples_per_sec: MIX_RATE,
                avg_bytes_per_sec: MIX_RATE * 4,
                block_align: 4,
                bits_per_sample: 16,
                cb_size: 0,
            };
            let mut h: HANDLE = std::ptr::null_mut();
            let r = waveOutOpen(&mut h, WAVE_MAPPER, &fmt, event as usize, 0, CALLBACK_EVENT);
            if r != 0 {
                CloseHandle(event);
                let _ = ready.send(Err(format!("waveOutOpen failed ({r})")));
                return;
            }
            let _ = ready.send(Ok(()));
            let size = std::mem::size_of::<WAVEHDR>() as u32;
            let mut bufs: Vec<Box<[i16]>> = (0..BUFFERS).map(|_| vec![0i16; FRAMES * 2].into_boxed_slice()).collect();
            let mut hdrs: Vec<Box<WAVEHDR>> = bufs
                .iter_mut()
                .map(|b| {
                    Box::new(WAVEHDR {
                        data: b.as_mut_ptr() as *mut i8,
                        buffer_length: (FRAMES * 4) as u32,
                        bytes_recorded: 0,
                        user: 0,
                        flags: 0,
                        loops: 0,
                        next: std::ptr::null_mut(),
                        reserved: 0,
                    })
                })
                .collect();
            for (b, hdr) in bufs.iter_mut().zip(hdrs.iter_mut()) {
                mixer.lock().unwrap_or_else(|e| e.into_inner()).mix(b);
                waveOutPrepareHeader(h, &mut **hdr, size);
                waveOutWrite(h, &mut **hdr, size);
            }
            while !stop.load(Ordering::Relaxed) {
                WaitForSingleObject(event, 50);
                for (b, hdr) in bufs.iter_mut().zip(hdrs.iter_mut()) {
                    if hdr.flags & WHDR_DONE != 0 {
                        mixer.lock().unwrap_or_else(|e| e.into_inner()).mix(b);
                        hdr.flags &= !WHDR_DONE;
                        waveOutWrite(h, &mut **hdr, size);
                    }
                }
            }
            waveOutReset(h);
            for hdr in hdrs.iter_mut() {
                waveOutUnprepareHeader(h, &mut **hdr, size);
            }
            waveOutClose(h);
            CloseHandle(event);
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn mci(cmd: &str) -> Result<String, u32> {
        let w = wide(cmd);
        let mut out = [0u16; 128];
        // SAFETY: NUL-terminated command, return buffer with its length.
        let r = unsafe { mciSendStringW(w.as_ptr(), out.as_mut_ptr(), out.len() as u32, std::ptr::null_mut()) };
        if r != 0 {
            return Err(r);
        }
        let n = out.iter().position(|&c| c == 0).unwrap_or(out.len());
        Ok(String::from_utf16_lossy(&out[..n]))
    }

    /// One music file played through MCI (`mpegvideo` handles the store `Music\N.mp3` files without a decoder of
    /// our own). Call from the thread that pumps the window messages.
    pub struct Music {
        open: bool,
    }

    const ALIAS: &str = "gangsters_music";

    impl Default for Music {
        fn default() -> Self {
            Music::new()
        }
    }

    impl Music {
        pub fn new() -> Music {
            Music { open: false }
        }

        /// Stops what plays and starts `path` from the beginning at `volume` (0..1000, see [`Music::set_volume`]; set
        /// before the play so a quiet setting never starts loud).
        pub fn play(&mut self, path: &std::path::Path, volume: u32) -> Result<(), String> {
            self.stop();
            let p = path.display().to_string().replace('"', "");
            mci(&format!("open \"{p}\" type mpegvideo alias {ALIAS}")).map_err(|e| format!("MCI open {p}: error {e}"))?;
            self.open = true;
            self.set_volume(volume);
            mci(&format!("play {ALIAS}")).map_err(|e| format!("MCI play {p}: error {e}"))?;
            Ok(())
        }

        /// Volume 0..1000 (MCI `setaudio ... volume`: the file's own level times volume / 1000, 0 silent; the
        /// file keeps playing).
        pub fn set_volume(&mut self, v: u32) {
            if self.open {
                let _ = mci(&format!("setaudio {ALIAS} volume to {}", v.min(1000)));
            }
        }

        /// True while a file is open and still playing (false after it ended or failed).
        pub fn is_playing(&self) -> bool {
            self.open && mci(&format!("status {ALIAS} mode")).map(|m| m == "playing" || m == "seeking").unwrap_or(false)
        }

        /// `CD_pause` 0x5151F0 (MCI_PAUSE): the file holds its place ([`Music::is_playing`] is false meanwhile).
        pub fn pause(&mut self) {
            if self.open {
                let _ = mci(&format!("pause {ALIAS}"));
            }
        }

        /// `CD_resume` 0x515240 (MCI_PLAY from the position): plays on after [`Music::pause`].
        pub fn resume(&mut self) {
            if self.open && mci(&format!("resume {ALIAS}")).is_err() {
                let _ = mci(&format!("play {ALIAS}"));
            }
        }

        pub fn stop(&mut self) {
            if self.open {
                let _ = mci(&format!("close {ALIAS}"));
                self.open = false;
            }
        }
    }

    impl Drop for Music {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_follow_directsound_units() {
        assert_eq!(centibels_to_gain(0), 1.0);
        assert_eq!(centibels_to_gain(-10000), 0.0);
        assert!((centibels_to_gain(-2000) - 0.1).abs() < 1e-6);
        let (l, r) = stereo_gains(0, 2000);
        assert!((l - 0.1).abs() < 1e-6 && r == 1.0);
        let (l, r) = stereo_gains(-600, -10000);
        assert!(l > 0.5 && r == 0.0);
    }

    #[test]
    fn mixes_ends_and_loops() {
        let pcm = Pcm::from_le_bytes(&[0x00, 0x10, 0x00, 0x20, 0x00, 0x30], MIX_RATE); // 4096, 8192, 12288
        let mut m = Mixer::new();
        let once = m.play(&pcm, 0, 0, false);
        let mut out = [0i16; 8];
        m.mix(&mut out);
        assert_eq!(out, [4096, 4096, 8192, 8192, 12288, 12288, 0, 0]);
        assert!(!m.is_playing(once));
        let lp = m.play(&pcm, 0, 10000, true); // right only
        m.mix(&mut out);
        assert_eq!(out, [0, 4096, 0, 8192, 0, 12288, 0, 4096]);
        assert!(m.is_playing(lp));
        m.play(&pcm, 0, 0, false);
        m.mix(&mut out); // looping voice continues at 8192; the new one starts
        assert_eq!(&out[..2], &[4096, 8192 + 4096]);
        assert_eq!(m.voices(), 1); // the 3-sample one-shot already ended inside that mix
        m.stop(lp);
        assert_eq!(m.voices(), 0);
    }

    #[test]
    fn frequency_change_updates_the_playing_voice_step() {
        let pcm = Pcm::from_le_bytes(&[0, 0, 1, 0, 2, 0, 3, 0, 4, 0], MIX_RATE);
        let mut m = Mixer::new();
        let voice = m.play(&pcm, 0, 0, true);
        m.set_frequency(voice, MIX_RATE * 2);
        let mut out = [0i16; 6];
        m.mix(&mut out);
        assert_eq!(out, [0, 0, 2, 2, 4, 4]);
    }

    #[test]
    fn short_loop_wraps_multiple_times_at_high_frequency() {
        let pcm = Pcm { samples: vec![100, 200, 300].into(), rate: MIX_RATE };
        let mut mixer = Mixer::new();
        let voice = mixer.play(&pcm, 0, 0, true);
        mixer.set_frequency(voice, MIX_RATE * 8);
        let mut out = [0; 8];
        mixer.mix(&mut out);
        assert_eq!(out, [100, 100, 300, 300, 200, 200, 100, 100]);
        mixer.paused = true;
        mixer.mix(&mut out);
        assert_eq!(out, [0; 8]);
        mixer.paused = false;
        mixer.mix(&mut out);
        assert_eq!(&out[..2], &[300, 300]);
        mixer.stop(voice);
        mixer.mix(&mut out);
        assert_eq!(out, [0; 8]);
    }

    #[test]
    fn resamples_by_stepping_and_clips() {
        let half = Pcm { samples: vec![30000i16, 30000, -100].into(), rate: MIX_RATE / 2 };
        let mut m = Mixer::new();
        m.play(&half, 0, 0, false);
        m.play(&half, 0, 0, false);
        let mut out = [0i16; 12];
        m.mix(&mut out);
        assert_eq!(out, [32767, 32767, 32767, 32767, 32767, 32767, 32767, 32767, -200, -200, -200, -200]);
        m.master = 0.0;
        assert_eq!(m.voices(), 0);
    }

    /// The focus-loss pause (0x732F50 / 0x7329B0): silence while paused, then the voice goes on where it was.
    #[test]
    fn pause_holds_the_voices() {
        let pcm = Pcm::from_le_bytes(&[0x00, 0x10, 0x00, 0x20, 0x00, 0x30], MIX_RATE);
        let mut m = Mixer::new();
        let v = m.play(&pcm, 0, 0, false);
        let mut out = [0i16; 2];
        m.mix(&mut out);
        assert_eq!(out, [4096, 4096]);
        m.paused = true;
        let mut out = [1i16; 4];
        m.mix(&mut out);
        assert_eq!(out, [0; 4]);
        assert!(m.is_playing(v));
        m.paused = false;
        let mut out = [0i16; 4];
        m.mix(&mut out);
        assert_eq!(out, [8192, 8192, 12288, 12288]);
    }
}
