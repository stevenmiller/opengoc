// SPDX-License-Identifier: GPL-3.0-or-later
//! PulseAudio output for the shared PCM mixer; MP3 music is decoded here and played on its own stream.
use super::{Mixer, MIX_RATE};
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

#[repr(C)]
struct SampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}
type Simple = *mut c_void;
type New = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    c_int,
    *const c_char,
    *const c_char,
    *const SampleSpec,
    *const c_void,
    *const c_void,
    *mut c_int,
) -> Simple;
type Write = unsafe extern "C" fn(Simple, *const c_void, usize, *mut c_int) -> c_int;
type Free = unsafe extern "C" fn(Simple);

#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
}

struct Api {
    handle: *mut c_void,
    new: New,
    write: Write,
    free: Free,
}
// The API handle and function pointers remain valid until the worker thread closes the library after its stream.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}
impl Api {
    fn load() -> Result<Self, String> {
        let lib = CString::new("libpulse-simple.so.0").unwrap();
        // SAFETY: NUL-terminated library and symbol names; the loaded library is kept alive in Api.
        let handle = unsafe { dlopen(lib.as_ptr(), 2) };
        if handle.is_null() {
            return Err("PulseAudio simple API (libpulse-simple.so.0) is unavailable".into());
        }
        unsafe fn symbol<T: Copy>(handle: *mut c_void, name: &'static [u8]) -> Result<T, String> {
            // SAFETY: caller retains the library handle; dlsym returns the requested exported symbol.
            let ptr = unsafe { dlsym(handle, name.as_ptr() as *const c_char) };
            if ptr.is_null() {
                return Err(format!(
                    "PulseAudio symbol {} is unavailable",
                    String::from_utf8_lossy(&name[..name.len() - 1])
                ));
            }
            // SAFETY: each symbol is loaded into its matching C function-pointer type below.
            Ok(unsafe { std::mem::transmute_copy(&ptr) })
        }
        let loaded = unsafe {
            Ok(Self {
                handle,
                new: symbol(handle, b"pa_simple_new\0")?,
                write: symbol(handle, b"pa_simple_write\0")?,
                free: symbol(handle, b"pa_simple_free\0")?,
            })
        };
        if loaded.is_err() {
            unsafe {
                dlclose(handle);
            }
        }
        loaded
    }
}
/// `pa_buffer_attr`; `u32::MAX` leaves a value to the server.
#[repr(C)]
struct BufferAttr {
    max_length: u32,
    target_length: u32,
    prebuf: u32,
    min_request: u32,
    fragment: u32,
}
/// About 90 ms queued (as the Windows device); the server's default can be seconds, which delays every effect.
fn buffer_attr(rate: u32, channels: u8) -> BufferAttr {
    let target_length = rate * u32::from(channels) * 2 * 9 / 100;
    BufferAttr { max_length: u32::MAX, target_length, prebuf: u32::MAX, min_request: u32::MAX, fragment: u32::MAX }
}
impl Api {
    /// Blocks until the server has taken all of `samples`; false when the stream failed.
    fn write_samples(&self, device: Simple, samples: &[i16]) -> bool {
        let mut error = 0;
        // SAFETY: `device` is the caller's open stream; `samples` is readable for exactly the byte length passed.
        unsafe { (self.write)(device, samples.as_ptr() as *const c_void, std::mem::size_of_val(samples), &mut error) >= 0 }
    }
}
impl Drop for Api {
    fn drop(&mut self) {
        unsafe {
            dlclose(self.handle);
        }
    }
}

pub struct AudioOut {
    mixer: Arc<Mutex<Mixer>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl AudioOut {
    pub fn open() -> Result<Self, String> {
        let api = Api::load()?;
        let mixer = Arc::new(Mutex::new(Mixer::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (m, s) = (mixer.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("opengoc-audio".into())
            .spawn(move || run(api, m, s, tx))
            .map_err(|e| e.to_string())?;
        match rx.recv() {
            Ok(Ok(())) => Ok(Self {
                mixer,
                stop,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err("PulseAudio worker stopped during startup".into())
            }
        }
    }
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
fn run(
    api: Api,
    mixer: Arc<Mutex<Mixer>>,
    stop: Arc<AtomicBool>,
    ready: mpsc::Sender<Result<(), String>>,
) {
    let app = CString::new("OpenGOC").unwrap();
    let stream = CString::new("Game audio").unwrap();
    let spec = SampleSpec {
        format: 3,
        rate: MIX_RATE,
        channels: 2,
    };
    let mut error = 0;
    let attr = buffer_attr(MIX_RATE, 2);
    // SAFETY: all strings and the sample spec remain alive for this call; PulseAudio copies the spec.
    let device = unsafe {
        (api.new)(
            std::ptr::null(),
            app.as_ptr(),
            1,
            std::ptr::null(),
            stream.as_ptr(),
            &spec,
            std::ptr::null(),
            &attr as *const BufferAttr as *const c_void,
            &mut error,
        )
    };
    if device.is_null() {
        let _ = ready.send(Err(format!("PulseAudio connection failed ({error})")));
        return;
    }
    let _ = ready.send(Ok(()));
    let mut samples = vec![0i16; 512 * 2];
    while !stop.load(Ordering::Relaxed) {
        mixer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .mix(&mut samples);
        if !api.write_samples(device, &samples) {
            break;
        }
    }
    // SAFETY: this worker is the sole owner of the PulseAudio stream.
    unsafe {
        (api.free)(device);
    }
}

/// MP3 playback decoded in-process and streamed to PulseAudio.
pub struct Music {
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    volume: Arc<AtomicU32>,
    playing: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl Default for Music {
    fn default() -> Self {
        Self::new()
    }
}
impl Music {
    pub fn new() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            volume: Arc::new(AtomicU32::new(1000)),
            playing: Arc::new(AtomicBool::new(false)),
            thread: None,
        }
    }
    pub fn play(&mut self, path: &Path, volume: u32) -> Result<(), String> {
        self.stop();
        let (stop, paused, playing) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let gain = Arc::new(AtomicU32::new(volume.min(1000)));
        let (tx, rx) = mpsc::channel();
        let (s, p, g, on) = (stop.clone(), paused.clone(), gain.clone(), playing.clone());
        let path = path.to_path_buf();
        let thread = std::thread::Builder::new()
            .name("opengoc-music".into())
            .spawn(move || play_mp3(path, s, p, g, on, tx))
            .map_err(|e| e.to_string())?;
        match rx.recv() {
            Ok(Ok(())) => {
                self.stop = stop;
                self.paused = paused;
                self.volume = gain;
                self.playing = playing;
                self.thread = Some(thread);
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err("MP3 music worker stopped during startup".into())
            }
        }
    }
    pub fn set_volume(&mut self, v: u32) {
        self.volume.store(v.min(1000), Ordering::Relaxed);
    }
    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }
    pub fn pause(&mut self) {
        self.paused.store(true, Ordering::Relaxed);
    }
    pub fn resume(&mut self) {
        self.paused.store(false, Ordering::Relaxed);
    }
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.playing.store(false, Ordering::Relaxed);
    }
}
impl Drop for Music {
    fn drop(&mut self) {
        self.stop();
    }
}

fn play_mp3(
    path: std::path::PathBuf,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    volume: Arc<AtomicU32>,
    playing: Arc<AtomicBool>,
    ready: mpsc::Sender<Result<(), String>>,
) {
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(e) => {
            let _ = ready.send(Err(format!("{}: {e}", path.display())));
            return;
        }
    };
    let mut decoder = minimp3::Decoder::new(file);
    let frame = match next_frame(&mut decoder) {
        Ok(f) => f,
        Err(e) => {
            let _ = ready.send(Err(format!("{}: MP3 decode failed: {e}", path.display())));
            return;
        }
    };
    let api = match Api::load() {
        Ok(a) => a,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let (device, error) = open_stream(&api, frame.sample_rate as u32, frame.channels as u8);
    if device.is_null() {
        let _ = ready.send(Err(format!("PulseAudio music stream failed ({error})")));
        return;
    }
    playing.store(true, Ordering::Relaxed);
    let _ = ready.send(Ok(()));
    let mut next = Some(frame);
    while !stop.load(Ordering::Relaxed) {
        if paused.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            continue;
        }
        let f = match next.take() {
            Some(f) => f,
            None => match next_frame(&mut decoder) {
                Ok(f) => f,
                Err(minimp3::Error::Eof) => break,
                Err(_) => break,
            },
        };
        if f.sample_rate as u32 != 0 {
            let gain = volume.load(Ordering::Relaxed).min(1000) as f32 / 1000.0;
            let data: Vec<i16> = f.data.iter().map(|s| (*s as f32 * gain) as i16).collect();
            if !api.write_samples(device, &data) {
                break;
            }
        }
    }
    playing.store(false, Ordering::Relaxed);
    // SAFETY: this worker owns the stream and closes it after playback ends.
    unsafe {
        (api.free)(device);
    }
}

fn next_frame<R: std::io::Read>(decoder: &mut minimp3::Decoder<R>) -> Result<minimp3::Frame, minimp3::Error> {
    loop {
        match decoder.next_frame() {
            Err(minimp3::Error::SkippedData | minimp3::Error::InsufficientData) => continue,
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a PulseAudio-compatible server"]
    fn pulse_stream_smoke() {
        let out = AudioOut::open().expect("connect to PulseAudio");
        let pcm = super::super::Pcm { samples: vec![0i16; 2205].into(), rate: MIX_RATE };
        let id = out.mixer().play(&pcm, 0, 0, false);
        std::thread::sleep(std::time::Duration::from_millis(600));
        assert!(!out.mixer().is_playing(id), "audio worker mixes and retires voices");
        // one second of sound takes about one second: the device is fed whole blocks at the mix rate
        let pcm = super::super::Pcm { samples: vec![0i16; MIX_RATE as usize].into(), rate: MIX_RATE };
        let id = out.mixer().play(&pcm, 0, 0, false);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(out.mixer().is_playing(id), "the voice is consumed faster than real time");
        std::thread::sleep(std::time::Duration::from_millis(1000));
        assert!(!out.mixer().is_playing(id), "the voice is consumed slower than real time");
    }
}

fn open_stream(api: &Api, rate: u32, channels: u8) -> (Simple, c_int) {
    let app = CString::new("OpenGOC").unwrap();
    let name = CString::new("Game music").unwrap();
    let spec = SampleSpec {
        format: 3,
        rate,
        channels,
    };
    let mut error = 0;
    let attr = buffer_attr(rate, channels);
    // SAFETY: strings and spec live for the duration of the call; PulseAudio copies them.
    let device = unsafe {
        (api.new)(
            std::ptr::null(),
            app.as_ptr(),
            1,
            std::ptr::null(),
            name.as_ptr(),
            &spec,
            std::ptr::null(),
            &attr as *const BufferAttr as *const c_void,
            &mut error,
        )
    };
    (device, error)
}
