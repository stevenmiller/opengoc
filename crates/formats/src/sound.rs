// SPDX-License-Identifier: GPL-3.0-or-later
//! `Sound/Sound.dat` sample bank and `Sound/*.raw` effects (docs/formats/sound.md).
//! Loaders: 0x6A57B0 (Sound.dat header/tables), 0x733460 (.raw, format built inline as WAVEFORMATEX).

use crate::{Error, Reader, Result};

/// All sounds are PCM, 16-bit signed little-endian, mono, 22 050 Hz. Sound.dat samples too: the streaming voice
/// set-up 0x7332C0 (reads from the open file at its `ftell`) builds the same `WAVEFORMATEX` (tag 1, 1 channel,
/// 0x5622 Hz, 0xAC44 bytes/s, align 2, 16 bits) as `Snd_load_raw` 0x733460, and `Sound_apply_voice` 0x6AACAD
/// sets the voice frequency to 22 050 (+ the Doppler shift).
pub const SAMPLE_RATE: u32 = 22_050;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// The 13 u32 of the header; see the spec for the known ones.
    pub raw: [u32; 13],
}

impl Header {
    /// Streaming cache size the game picks for the machine's physical memory.
    pub fn cache_size(&self, physical_memory: u32) -> u32 {
        if physical_memory < self.raw[3] {
            self.raw[4]
        } else if physical_memory < self.raw[5] {
            self.raw[6]
        } else {
            self.raw[7]
        }
    }
}

/// One sample: where its PCM data lives in Sound.dat, and playback parameters (docs/systems/audio.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub offset: u32,
    pub len: u32,
    pub id: u32,
    /// Byte 0 priority (0x6A78C0 sorts candidates by it, lower first), byte 1 number of extra copies of the
    /// buffer (how many may play at once − 1), byte 2 looping (0x6AB3E0).
    pub flags: u32,
    /// Loudness 0..4999 (index into `Data\Log.dat`), silent-beyond distance, full-volume distance, Doppler
    /// factor, "only every n-th scan" (see the accessors).
    pub params: [u32; 5],
}

impl Sample {
    pub fn priority(&self) -> u8 {
        self.flags as u8
    }
    /// Extra DirectSound copies of the buffer (0x6AA630): at most `1 + extra_copies` may sound at once.
    pub fn extra_copies(&self) -> u8 {
        (self.flags >> 8) as u8
    }
    pub fn looping(&self) -> bool {
        (self.flags >> 16) as u8 != 0
    }
    /// Loudness 0..4999, converted to DirectSound hundredths of a dB by [`LogTable`].
    pub fn loudness(&self) -> u32 {
        self.params[0]
    }
    /// Beyond this distance (pixels from the screen centre) the sample is not heard (0x6AA240).
    pub fn max_distance(&self) -> u32 {
        self.params[1]
    }
    /// Up to this distance the sample plays at full loudness; between the two it fades linearly.
    pub fn full_distance(&self) -> u32 {
        self.params[2]
    }
    /// Doppler factor (byte; frequency shift by the change of distance, 0x6AABD0).
    pub fn doppler(&self) -> u8 {
        self.params[3] as u8
    }
    /// Non-zero: the ambient scan only (re)starts the sample on every n-th scan (0x6AB3E0).
    pub fn every_nth(&self) -> u32 {
        self.params[4]
    }
}

/// `Data\Log.dat`: 5000 i16, loudness 0..4999 → DirectSound volume in hundredths of a dB (−10000 = silent,
/// 0 = full). Read by 0x6A57B0 into the sound manager `+0x6C`; used for volumes and pans (0x6AABD0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogTable(pub Vec<i16>);

impl LogTable {
    pub fn parse(data: &[u8]) -> Result<LogTable> {
        let r = Reader::new(data, "Log.dat");
        (0..5000).map(|i| r.i16(2 * i)).collect::<Result<Vec<_>>>().map(LogTable)
    }
    /// Volume in hundredths of a dB for a loudness (clamped to 0..4999).
    pub fn centibels(&self, loudness: i32) -> i32 {
        self.0[loudness.clamp(0, 4999) as usize] as i32
    }
}

/// A RIFF WAV file (speech samples `Samples\{Male,Female}\*.wav`, tutorial voices): all shipped files are PCM
/// mono 16-bit 22 050 Hz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wav<'a> {
    pub format: u16,
    pub channels: u16,
    pub rate: u32,
    pub bits: u16,
    pub data: &'a [u8],
}

pub fn parse_wav(data: &[u8]) -> Result<Wav<'_>> {
    let r = Reader::new(data, "WAV");
    if r.bytes(0, 4)? != b"RIFF" || r.bytes(8, 4)? != b"WAVE" {
        return Err(Error::Invalid("not a RIFF WAVE file".into()));
    }
    let mut p = 12;
    let mut fmt = None;
    while p + 8 <= data.len() {
        let id = r.bytes(p, 4)?;
        let n = r.u32(p + 4)? as usize;
        if id == b"fmt " {
            let b = r.bytes(p + 8, 16)?;
            let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
            fmt = Some((u16_at(0), u16_at(2), u32::from_le_bytes([b[4], b[5], b[6], b[7]]), u16_at(14)));
        } else if id == b"data" {
            let (format, channels, rate, bits) = fmt.ok_or_else(|| Error::Invalid("WAV: data before fmt".into()))?;
            let n = n.min(data.len() - (p + 8));
            return Ok(Wav { format, channels, rate, bits, data: &data[p + 8..p + 8 + n] });
        }
        p += 8 + n + (n & 1);
    }
    Err(Error::Invalid("WAV: no data chunk".into()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundBank {
    pub header: Header,
    pub samples: Vec<Sample>,
    /// 60-byte records after the sample table (2 in the shipped file).
    pub records: Vec<[u32; 15]>,
}

pub fn parse_bank(data: &[u8]) -> Result<SoundBank> {
    let r = Reader::new(data, "Sound.dat");
    let mut raw = [0u32; 13];
    for (i, v) in raw.iter_mut().enumerate() {
        *v = r.u32(4 * i)?;
    }
    let (ns, nr) = (raw[8] as usize, raw[12] as usize);
    let mut p = 0x34;
    let mut samples = Vec::with_capacity(ns);
    for _ in 0..ns {
        let f = |k: usize| r.u32(p + 4 * k);
        let s = Sample { offset: f(0)?, len: f(1)?, id: f(2)?, flags: f(3)?, params: [f(4)?, f(5)?, f(6)?, f(7)?, f(8)?] };
        if s.offset as usize + s.len as usize > data.len() {
            return Err(Error::Invalid(format!("Sound.dat: sample {} runs past the end", s.id)));
        }
        samples.push(s);
        p += 36;
    }
    let mut records = Vec::with_capacity(nr);
    for _ in 0..nr {
        let mut rec = [0u32; 15];
        for (k, v) in rec.iter_mut().enumerate() {
            *v = r.u32(p + 4 * k)?;
        }
        records.push(rec);
        p += 60;
    }
    Ok(SoundBank { header: Header { raw }, samples, records })
}

/// PCM bytes of one sample.
pub fn sample_data<'a>(bank_file: &'a [u8], s: &Sample) -> &'a [u8] {
    &bank_file[s.offset as usize..(s.offset + s.len) as usize]
}

/// Wraps 16-bit mono PCM in a WAV file (for tools; the game itself has no headers).
pub fn to_wav(pcm: &[u8]) -> Vec<u8> {
    let mut w = Vec::with_capacity(pcm.len() + 44);
    w.extend(b"RIFF");
    w.extend((36 + pcm.len() as u32).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes()); // PCM
    w.extend(1u16.to_le_bytes()); // mono
    w.extend(SAMPLE_RATE.to_le_bytes());
    w.extend((SAMPLE_RATE * 2).to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend((pcm.len() as u32).to_le_bytes());
    w.extend(pcm);
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_samples_tile_the_file() {
        let Some(g) = crate::test_game_dir() else { return };
        let d = g.read("Sound/Sound.dat").unwrap();
        let b = parse_bank(&d).unwrap();
        assert_eq!(b.samples.len(), 75);
        let mut spans: Vec<_> = b.samples.iter().map(|s| (s.offset, s.offset + s.len)).collect();
        spans.sort();
        assert_eq!(spans[0].0 as usize, 0x34 + 75 * 36 + 2 * 60);
        assert!(spans.windows(2).all(|w| w[0].1 == w[1].0));
        assert_eq!(spans.last().unwrap().1 as usize, d.len());
        assert_eq!(b.header.cache_size(16 << 20), 512 << 10);
    }

    #[test]
    fn sample_fields_and_log_table() {
        let Some(g) = crate::test_game_dir() else { return };
        let b = parse_bank(&g.read("Sound/Sound.dat").unwrap()).unwrap();
        // 0x27/0x28 (marker sounds, 0x6ABB70): priority 1, one extra copy, heard up to 10 700 px
        let s = b.samples[0x27];
        assert_eq!((s.priority(), s.extra_copies(), s.looping()), (1, 2, false));
        assert_eq!((s.loudness(), s.max_distance(), s.full_distance()), (4999, 10700, 5350));
        assert!(b.samples[0x16].looping());
        let log = LogTable::parse(&g.read("Data/Log.dat").unwrap()).unwrap();
        assert_eq!((log.centibels(0), log.centibels(2000), log.centibels(4999)), (-10000, -1432, 0));
    }

    #[test]
    fn speech_wavs_are_22k_mono_16bit() {
        let Some(g) = crate::test_game_dir() else { return };
        for f in ["Samples/Male/Kill1.wav", "Samples/Female/OKnormal1.wav", "Samples/ManDie.wav", "Tutorials/WAV/00000.WAV"] {
            let d = g.read(f).unwrap();
            let w = parse_wav(&d).unwrap();
            assert_eq!((w.format, w.channels, w.rate, w.bits), (1, 1, SAMPLE_RATE, 16), "{f}");
            assert!(w.data.len() > 1000);
        }
        let w = to_wav(&[1, 0, 2, 0]);
        assert_eq!(parse_wav(&w).unwrap().data, &[1, 0, 2, 0]);
    }

    #[test]
    fn wav_header() {
        let w = to_wav(&[0, 0, 1, 0]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(w.len(), 48);
    }
}
