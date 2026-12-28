// SPDX-License-Identifier: GPL-3.0-or-later
//! AudioToolbox output. Each queue has one producer thread. The system callback only
//! returns a buffer; neither the mixer lock nor file I/O runs on the audio thread.
use super::{Mixer, MIX_RATE};
use std::ffi::c_void;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

type Handle = *mut c_void;
const FRAMES: u32 = 512;
const FRAME_BYTES: u32 = 4;
const BUFFERS: usize = 3;

#[repr(C)]
struct StreamDescription {
    rate: f64,
    format: u32,
    flags: u32,
    packet_bytes: u32,
    packet_frames: u32,
    frame_bytes: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

impl StreamDescription {
    fn stereo(rate: u32) -> Self {
        Self {
            rate: rate.into(),
            format: u32::from_be_bytes(*b"lpcm"),
            flags: (1 << 2) | (1 << 3), // signed integer, packed, little endian
            packet_bytes: FRAME_BYTES,
            packet_frames: 1,
            frame_bytes: FRAME_BYTES,
            channels: 2,
            bits: 16,
            reserved: 0,
        }
    }
}

// Only the public prefix of AudioQueueBuffer. Allocated and freed by the queue.
#[repr(C)]
struct Buffer {
    capacity: u32,
    data: Handle,
    size: u32,
}

// AudioBufferList with one interleaved AudioBuffer.
#[repr(C)]
struct BufferList {
    count: u32,
    buffer: AudioBuffer,
}

#[repr(C)]
struct AudioBuffer {
    channels: u32,
    bytes: u32,
    data: Handle,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFURLCreateFromFileSystemRepresentation(allocator: Handle, path: *const u8, len: isize, directory: u8)
        -> Handle;
    fn CFRelease(object: Handle);
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(
        format: *const StreamDescription,
        callback: extern "C" fn(Handle, Handle, *mut Buffer),
        context: Handle,
        run_loop: Handle,
        mode: Handle,
        flags: u32,
        queue: *mut Handle,
    ) -> i32;
    fn AudioQueueAllocateBuffer(queue: Handle, bytes: u32, buffer: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(queue: Handle, buffer: *mut Buffer, packets: u32, descriptions: *const c_void) -> i32;
    fn AudioQueueStart(queue: Handle, time: *const c_void) -> i32;
    fn AudioQueuePause(queue: Handle) -> i32;
    fn AudioQueueSetParameter(queue: Handle, parameter: u32, value: f32) -> i32;
    fn AudioQueueDispose(queue: Handle, immediate: u8) -> i32;
    fn ExtAudioFileOpenURL(url: Handle, file: *mut Handle) -> i32;
    fn ExtAudioFileSetProperty(file: Handle, property: u32, size: u32, value: *const c_void) -> i32;
    fn ExtAudioFileRead(file: Handle, frames: *mut u32, data: *mut BufferList) -> i32;
    fn ExtAudioFileDispose(file: Handle) -> i32;
}

fn check(status: i32) -> Result<(), String> {
    if status == 0 {
        Ok(())
    } else {
        Err(format!("AudioToolbox error {status}"))
    }
}

struct Decoder(Handle);
impl Decoder {
    fn open(path: &Path, format: &StreamDescription) -> Result<Self, String> {
        let bytes = path.as_os_str().as_bytes();
        let mut file = null_mut();
        // SAFETY: the path bytes and format outlive both synchronous calls. Balance the
        // owned URL even on failure, and take ownership of the file before setting its format.
        unsafe {
            let url = CFURLCreateFromFileSystemRepresentation(null_mut(), bytes.as_ptr(), bytes.len() as isize, 0);
            if url.is_null() {
                return Err("Invalid music file URL".into());
            }
            let status = ExtAudioFileOpenURL(url, &mut file);
            CFRelease(url);
            check(status)?;
            let decoder = Self(file);
            check(ExtAudioFileSetProperty(
                file,
                u32::from_be_bytes(*b"cfmt"),
                std::mem::size_of_val(format) as u32,
                std::ptr::from_ref(format).cast(),
            ))?;
            Ok(decoder)
        }
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: only the worker owns this open file.
        unsafe {
            ExtAudioFileDispose(self.0);
        }
    }
}

enum Message {
    Free(usize),
    Volume(u32),
    Pause(bool),
    Stop,
}

extern "C" fn returned(context: Handle, _: Handle, buffer: *mut Buffer) {
    // SAFETY: the shared sender lives through synchronous disposal. Never dereference
    // the returned buffer here: ownership moves back to the single producer.
    let tx = unsafe { &*context.cast::<mpsc::Sender<Message>>() };
    let _ = tx.send(Message::Free(buffer as usize));
}

struct Queue {
    handle: Handle,
    context: Arc<mpsc::Sender<Message>>,
}
impl Drop for Queue {
    fn drop(&mut self) {
        // SAFETY: immediate disposal stops callbacks before their context is freed.
        unsafe {
            AudioQueueDispose(self.handle, 1);
        }
    }
}

impl Queue {
    fn open(format: &StreamDescription, sender: mpsc::Sender<Message>) -> Result<Self, String> {
        let context = Arc::new(sender);
        let mut handle = null_mut();
        // SAFETY: stable context address; null run loop selects the system callback thread.
        unsafe {
            check(AudioQueueNewOutput(
                format,
                returned,
                Arc::as_ptr(&context).cast_mut().cast(),
                null_mut(),
                null_mut(),
                0,
                &mut handle,
            ))?;
        }
        let queue = Self { handle, context };
        for _ in 0..BUFFERS {
            let mut buffer = null_mut();
            // SAFETY: the queue is live and owns the allocated buffers until disposal.
            unsafe {
                check(AudioQueueAllocateBuffer(handle, FRAMES * FRAME_BYTES, &mut buffer))?;
            }
            let _ = queue.context.send(Message::Free(buffer as usize));
        }
        Ok(queue)
    }

    fn volume(&self, v: u32) -> Result<(), String> {
        // SAFETY: parameter 1 is kAudioQueueParam_Volume on a live output queue.
        unsafe { check(AudioQueueSetParameter(self.handle, 1, v.min(1000) as f32 / 1000.0)) }
    }
}

enum Source {
    Effects(Arc<Mutex<Mixer>>),
    Music(PathBuf, u32),
}

fn produce(
    source: Source,
    sender: mpsc::Sender<Message>,
    rx: mpsc::Receiver<Message>,
    ready: &mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let (rate, volume) = match &source {
        Source::Effects(_) => (MIX_RATE, 1000),
        Source::Music(_, volume) => (44_100, *volume),
    };
    let format = StreamDescription::stereo(rate);
    let decoder = match &source {
        Source::Music(path, _) => Some(Decoder::open(path, &format)?),
        Source::Effects(_) => None,
    };
    let queue = Queue::open(&format, sender)?;
    queue.volume(volume)?;
    let mut started = false;
    let mut pending = 0;
    let mut initial = BUFFERS;
    let mut eof = false;
    while let Ok(message) = rx.recv() {
        // SAFETY: only this worker calls the live queue. Free messages come only from
        // allocation or completion, so a buffer is exclusively ours until re-enqueued.
        unsafe {
            match message {
                Message::Stop => break,
                Message::Pause(true) => check(AudioQueuePause(queue.handle))?,
                Message::Pause(false) => check(AudioQueueStart(queue.handle, null()))?,
                Message::Volume(v) => queue.volume(v)?,
                Message::Free(address) => {
                    // All allocation messages precede any completion, even for a short file.
                    if initial != 0 {
                        initial -= 1;
                    } else {
                        pending -= 1;
                    }
                    let buffer = address as *mut Buffer;
                    let data = (*buffer).data;
                    let mut frames = FRAMES;
                    if eof {
                        frames = 0;
                    } else if let Some(file) = &decoder {
                        let mut list = BufferList {
                            count: 1,
                            buffer: AudioBuffer {
                                channels: 2,
                                bytes: FRAMES * FRAME_BYTES,
                                data,
                            },
                        };
                        check(ExtAudioFileRead(file.0, &mut frames, &mut list))?;
                        eof = frames == 0;
                    } else if let Source::Effects(mixer) = &source {
                        // An allocated queue buffer need not be initialized yet.
                        data.write_bytes(0, (FRAMES * FRAME_BYTES) as usize);
                        let samples = std::slice::from_raw_parts_mut(data.cast::<i16>(), FRAMES as usize * 2);
                        mixer.lock().unwrap_or_else(|e| e.into_inner()).mix(samples);
                    }
                    if frames > 0 {
                        (*buffer).size = frames * FRAME_BYTES;
                        check(AudioQueueEnqueueBuffer(queue.handle, buffer, 0, null()))?;
                        pending += 1;
                    }
                    if pending == 0 {
                        if !started {
                            return Err("Empty music file".into());
                        }
                        break;
                    }
                    if !started && initial == 0 {
                        check(AudioQueueStart(queue.handle, null()))?;
                        started = true;
                        let _ = ready.send(Ok(()));
                    }
                }
            }
        }
    }
    Ok(())
}

struct Stream {
    tx: mpsc::Sender<Message>,
    worker: Option<JoinHandle<()>>,
}
impl Stream {
    fn open(source: Source) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        let (ready, result) = mpsc::channel();
        let sender = tx.clone();
        let worker = std::thread::Builder::new()
            .name("opengoc-audio".into())
            .spawn(move || {
                if let Err(e) = produce(source, sender, rx, &ready) {
                    let _ = ready.send(Err(e));
                }
            })
            .map_err(|e| e.to_string())?;
        let stream = Self {
            tx,
            worker: Some(worker),
        };
        result.recv().map_err(|e| e.to_string())??;
        Ok(stream)
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.tx.send(Message::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub struct AudioOut {
    mixer: Arc<Mutex<Mixer>>,
    _stream: Stream,
}
impl AudioOut {
    pub fn open() -> Result<Self, String> {
        let mixer = Arc::new(Mutex::new(Mixer::new()));
        let stream = Stream::open(Source::Effects(mixer.clone()))?;
        Ok(Self { mixer, _stream: stream })
    }
    pub fn mixer(&self) -> MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Default)]
pub struct Music(Option<Stream>);
impl Music {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn play(&mut self, path: &Path, volume: u32) -> Result<(), String> {
        self.stop();
        self.0 = Some(Stream::open(Source::Music(path.into(), volume))?);
        Ok(())
    }
    pub fn is_playing(&self) -> bool {
        self.0
            .as_ref()
            .and_then(|s| s.worker.as_ref())
            .is_some_and(|w| !w.is_finished())
    }
    fn send(&self, message: Message) {
        if let Some(s) = &self.0 {
            let _ = s.tx.send(message);
        }
    }
    pub fn set_volume(&mut self, v: u32) {
        self.send(Message::Volume(v));
    }
    pub fn pause(&mut self) {
        self.send(Message::Pause(true));
    }
    pub fn resume(&mut self) {
        self.send(Message::Pause(false));
    }
    pub fn stop(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_toolbox_layout_and_stereo_format() {
        let format = StreamDescription::stereo(MIX_RATE);
        assert_eq!(std::mem::size_of_val(&format), 40);
        assert_eq!(std::mem::offset_of!(Buffer, size), 16);
        assert_eq!(std::mem::offset_of!(BufferList, buffer), 8);
        assert_eq!(std::mem::offset_of!(AudioBuffer, data), 8);
        assert_eq!(format.frame_bytes * 8, format.channels * format.bits);
    }
    #[test]
    fn missing_music_does_not_leave_a_worker_running() {
        let mut music = Music::new();
        assert!(music.play(Path::new("/nonexistent/opengoc-missing.mp3"), 500).is_err());
        assert!(!music.is_playing());
    }
    #[test]
    #[ignore = "requires a Mac audio output device"]
    fn audio_queue_recycles_buffers() {
        let out = AudioOut::open().unwrap();
        let pcm = super::super::Pcm {
            samples: vec![0; 2205].into(),
            rate: MIX_RATE,
        };
        let id = out.mixer().play(&pcm, 0, 0, false);
        std::thread::sleep(std::time::Duration::from_millis(600));
        assert!(!out.mixer().is_playing(id));
    }
}
