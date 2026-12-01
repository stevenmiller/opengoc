// SPDX-License-Identifier: GPL-3.0-or-later
//! Smacker video files (`Video\*.smk`, `Video\Cut\*.smk`; the original plays them with RAD's `SMACKW32.DLL`).
//! Spec: docs/formats/smk.md.
//!
//! The game ships version 2 files (`SMK2`): 8-bit paletted frames, 4×4 blocks coded with four Huffman "big trees"
//! (MMAP, MCLR, FULL, TYPE), a palette chunk per frame that changes it, and up to seven audio tracks coded as
//! Huffman-packed sample deltas. [`Smk::parse`] reads the header, the frame table and the trees; a [`Decoder`]
//! turns the frames into an index buffer and a palette, one after the other; [`Smk::audio`] unpacks a whole audio
//! track. Checked against `SMACKW32.DLL` itself (frame hashes in the tests).

use crate::{Error, Result};
use std::borrow::Borrow;

/// Header flag: the file has a ring frame (one frame more than `frames`, the loop back to frame 1).
pub const FLAG_RING: u32 = 1;
/// Header flags: the frame is shown with every line doubled / interlaced (height × 2).
pub const FLAG_Y_INTERLACE: u32 = 2;
pub const FLAG_Y_DOUBLE: u32 = 4;

/// An audio track of the header (`AudioRate[k]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Track {
    /// Bit 31: Huffman-packed deltas; else raw PCM.
    pub compressed: bool,
    /// 16-bit samples (else 8-bit unsigned).
    pub bits16: bool,
    pub stereo: bool,
    /// Samples per second.
    pub rate: u32,
}

/// The block run lengths of a TYPE code (`(code >> 2) & 0x3F`).
const RUNS: [u32; 64] = {
    let mut r = [0u32; 64];
    let mut i = 0;
    while i < 59 {
        r[i] = i as u32 + 1;
        i += 1;
    }
    r[59] = 128;
    r[60] = 256;
    r[61] = 512;
    r[62] = 1024;
    r[63] = 2048;
    r
};

/// 6-bit palette components to 8 bits as `SMACKW32.DLL` gives them (`v << 2 | v >> 4`; checked by the frame
/// hashes: a rounded `v * 255 / 63` differs from v = 48 on).
fn pal6(v: u8) -> u8 {
    let v = v & 0x3F;
    v << 2 | v >> 4
}

/// LSB-first bit reader; reading past the end gives zero bits.
struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
}

impl<'a> Bits<'a> {
    fn new(d: &'a [u8]) -> Self {
        Bits { d, pos: 0 }
    }
    #[inline]
    fn bit(&mut self) -> u32 {
        let b = self.d.get(self.pos >> 3).map_or(0, |&b| u32::from(b >> (self.pos & 7)) & 1);
        self.pos += 1;
        b
    }
    fn bits(&mut self, n: u32) -> u32 {
        (0..n).fold(0, |v, i| v | (self.bit() << i))
    }
    fn overrun(&self) -> bool {
        self.pos > self.d.len() * 8
    }
}

/// An 8-bit Huffman tree: `nodes[i]` is a leaf value (`< 0x100`) or a branch `NODE | right child index` whose
/// left child follows it. Empty (absent) trees decode 0 without reading bits.
#[derive(Debug, Clone, Default)]
struct SmallTree {
    nodes: Vec<u32>,
}

impl SmallTree {
    /// A tree in the header / an audio chunk: a presence bit, then the tree and a terminating 0 bit.
    fn read(b: &mut Bits) -> Result<SmallTree> {
        let mut t = SmallTree::default();
        if b.bit() == 1 {
            t.build(b, 0)?;
            b.bit();
        }
        Ok(t)
    }
    fn build(&mut self, b: &mut Bits, depth: u32) -> Result<()> {
        if depth > 32 || self.nodes.len() > 0x1000 || b.overrun() {
            return Err(Error::Invalid("smk: bad 8-bit Huffman tree".into()));
        }
        if b.bit() == 0 {
            self.nodes.push(b.bits(8));
            return Ok(());
        }
        let at = self.nodes.len();
        self.nodes.push(NODE);
        self.build(b, depth + 1)?;
        self.nodes[at] = NODE | self.nodes.len() as u32;
        self.build(b, depth + 1)
    }
    #[inline]
    fn get(&self, b: &mut Bits) -> u32 {
        if self.nodes.is_empty() {
            return 0;
        }
        let mut i = 0usize;
        loop {
            let n = self.nodes[i];
            if n & NODE == 0 {
                return n;
            }
            i = if b.bit() == 1 { (n & !NODE) as usize } else { i + 1 };
        }
    }
}

/// A 16-bit "big tree": leaves are `low | high << 8` read through two [`SmallTree`]s; three escape values mark
/// leaves whose value is the code cache (`last`), which follows the decoded values.
#[derive(Debug, Clone)]
struct BigTree {
    /// Leaf: the value; branch: `NODE | size of the left subtree` (the left subtree follows the branch).
    vals: Vec<u32>,
    last: [usize; 3],
}

const NODE: u32 = 0x8000_0000;

impl BigTree {
    fn empty() -> BigTree {
        BigTree { vals: vec![0, 0], last: [1, 1, 1] }
    }

    fn read(b: &mut Bits) -> Result<BigTree> {
        if b.bit() == 0 {
            return Ok(BigTree::empty());
        }
        let lo = SmallTree::read(b)?;
        let hi = SmallTree::read(b)?;
        let esc = [b.bits(16), b.bits(16), b.bits(16)];
        let mut t = BigTree { vals: Vec::new(), last: [usize::MAX; 3] };
        t.build(b, &lo, &hi, &esc, 0)?;
        b.bit();
        for k in 0..3 {
            if t.last[k] == usize::MAX {
                t.last[k] = t.vals.len();
                t.vals.push(0);
            }
        }
        Ok(t)
    }

    /// Returns the number of entries of the subtree.
    fn build(&mut self, b: &mut Bits, lo: &SmallTree, hi: &SmallTree, esc: &[u32; 3], depth: u32) -> Result<usize> {
        if depth > 32 || self.vals.len() > 0x10_0000 || b.overrun() {
            return Err(Error::Invalid("smk: bad 16-bit Huffman tree".into()));
        }
        if b.bit() == 0 {
            let mut v = lo.get(b) | hi.get(b) << 8;
            if let Some(k) = esc.iter().position(|&e| e == v) {
                self.last[k] = self.vals.len();
                v = 0;
            }
            self.vals.push(v);
            return Ok(1);
        }
        let at = self.vals.len();
        self.vals.push(NODE);
        let l = self.build(b, lo, hi, esc, depth + 1)?;
        self.vals[at] = NODE | l as u32;
        let r = self.build(b, lo, hi, esc, depth + 1)?;
        Ok(1 + l + r)
    }

    /// The escape (cache) leaves to 0: at the start of each frame.
    fn reset(&mut self) {
        for k in self.last {
            self.vals[k] = 0;
        }
    }

    #[inline]
    fn get(&mut self, b: &mut Bits) -> u32 {
        let mut i = 0usize;
        while self.vals[i] & NODE != 0 {
            if b.bit() == 1 {
                i += (self.vals[i] & !NODE) as usize;
            }
            i += 1;
        }
        let v = self.vals[i];
        let [a, b1, c] = self.last;
        if v != self.vals[a] {
            self.vals[c] = self.vals[b1];
            self.vals[b1] = self.vals[a];
            self.vals[a] = v;
        }
        v
    }
}

/// A frame's palette chunk, audio chunks and video data ([`Smk::parts`]).
type Parts<'a> = (Option<&'a [u8]>, [Option<&'a [u8]>; 7], &'a [u8]);

/// A parsed Smacker file (the bytes are kept; frames are decoded by a [`Decoder`]).
#[derive(Debug, Clone)]
pub struct Smk {
    pub width: u32,
    pub height: u32,
    /// Frames to show (without the ring frame).
    pub frames: u32,
    /// Time per frame in microseconds (`FrameRate` > 0: milliseconds, < 0: tens of microseconds, 0: 100 ms).
    pub frame_us: u32,
    pub flags: u32,
    pub tracks: [Option<Track>; 7],
    data: Vec<u8>,
    /// Per frame: offset, size, type byte (bit 0 palette, bit 1 + k audio track k).
    index: Vec<(usize, usize, u8)>,
    trees: [BigTree; 4],
}

fn u32at(d: &[u8], o: usize) -> Result<u32> {
    d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or(Error::Truncated { what: "smk", need: o + 4, have: d.len() })
}

impl Smk {
    pub fn parse(data: Vec<u8>) -> Result<Smk> {
        if data.len() < 104 {
            return Err(Error::Truncated { what: "smk header", need: 104, have: data.len() });
        }
        if &data[0..3] != b"SMK" || !matches!(data[3], b'2' | b'4') {
            return Err(Error::Invalid("smk: no SMK2 / SMK4 signature".into()));
        }
        if data[3] == b'4' {
            // version 4 adds block modes this decoder does not know; the game ships only version 2
            return Err(Error::Invalid("smk: SMK4 not supported".into()));
        }
        let (width, height, frames) = (u32at(&data, 4)?, u32at(&data, 8)?, u32at(&data, 12)?);
        let rate = u32at(&data, 16)? as i32;
        let frame_us = match rate {
            r if r > 0 => r as u32 * 1000,
            r if r < 0 => r.unsigned_abs() * 10,
            _ => 100_000,
        };
        let flags = u32at(&data, 20)?;
        let trees_size = u32at(&data, 52)? as usize;
        let mut tracks = [None; 7];
        for (k, t) in tracks.iter_mut().enumerate() {
            let a = u32at(&data, 72 + 4 * k)?;
            if a & 0x4000_0000 != 0 {
                *t = Some(Track { compressed: a & 0x8000_0000 != 0, bits16: a & 0x2000_0000 != 0, stereo: a & 0x1000_0000 != 0, rate: a & 0xFF_FFFF });
            }
        }
        if width == 0 || height == 0 || width > 4096 || height > 4096 || frames > 1_000_000 {
            return Err(Error::Invalid(format!("smk: size {width}x{height}, {frames} frames")));
        }
        let n = frames as usize + usize::from(flags & FLAG_RING != 0);
        let sizes = 104;
        let types = sizes + 4 * n;
        let trees_at = types + n;
        let mut off = trees_at + trees_size;
        if data.len() < off {
            return Err(Error::Truncated { what: "smk frame table / trees", need: off, have: data.len() });
        }
        let mut index = Vec::with_capacity(n);
        for i in 0..n {
            let size = (u32at(&data, sizes + 4 * i)? & !3) as usize;
            index.push((off, size, data[types + i]));
            off += size;
        }
        let mut b = Bits::new(&data[trees_at..trees_at + trees_size]);
        let trees = [BigTree::read(&mut b)?, BigTree::read(&mut b)?, BigTree::read(&mut b)?, BigTree::read(&mut b)?];
        Ok(Smk { width, height, frames, frame_us, flags, tracks, data, index, trees })
    }

    /// The bytes of frame `i` split in its parts: palette chunk (without its size byte), the audio chunk of each
    /// track (without its length), the video data.
    fn parts(&self, i: usize) -> Result<Parts<'_>> {
        let &(off, size, ty) = self.index.get(i).ok_or(Error::Invalid(format!("smk: no frame {i}")))?;
        let f = self.data.get(off..off + size).ok_or(Error::Truncated { what: "smk frame", need: off + size, have: self.data.len() })?;
        let mut p = 0usize;
        let short = || Error::Invalid(format!("smk: frame {i} parts longer than the frame"));
        let mut pal = None;
        if ty & 1 != 0 {
            let len = usize::from(*f.first().ok_or_else(short)?) * 4;
            pal = Some(f.get(1..len.max(1)).ok_or_else(short)?);
            p = len.max(1);
        }
        let mut audio = [None; 7];
        for (k, a) in audio.iter_mut().enumerate() {
            if ty & (2 << k) != 0 {
                let len = u32at(f, p).map_err(|_| short())? as usize;
                *a = Some(f.get(p + 4..p + len.max(4)).ok_or_else(short)?);
                p += len.max(4);
            }
        }
        Ok((pal, audio, f.get(p..).ok_or_else(short)?))
    }

    /// A decoder from the first frame.
    pub fn decoder(&self) -> Decoder<&Smk> {
        Decoder::new(self)
    }

    /// A decoder that owns the file (a player that steps it over time).
    pub fn into_decoder(self) -> Decoder<Smk> {
        Decoder::new(self)
    }

    /// The whole audio track `k` as interleaved signed 16-bit samples (8-bit tracks scaled up).
    pub fn audio(&self, k: usize) -> Result<Vec<i16>> {
        let Some(t) = self.tracks.get(k).copied().flatten() else { return Ok(Vec::new()) };
        let mut out = Vec::new();
        for i in 0..self.frames as usize {
            if let Some(a) = self.parts(i)?.1[k] {
                decode_audio(a, t, &mut out)?;
            }
        }
        Ok(out)
    }
}

/// Unpacks one audio chunk of track `t` (appends to `out`).
pub fn decode_audio(a: &[u8], t: Track, out: &mut Vec<i16>) -> Result<()> {
    if !t.compressed {
        if t.bits16 {
            out.extend(a.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)));
        } else {
            out.extend(a.iter().map(|&v| (i16::from(v) - 128) << 8));
        }
        return Ok(());
    }
    let unp = u32at(a, 0)? as usize;
    let mut b = Bits::new(&a[4..]);
    if b.bit() == 0 {
        return Ok(());
    }
    let stereo = b.bit() == 1;
    let bits16 = b.bit() == 1;
    if stereo != t.stereo || bits16 != t.bits16 {
        return Err(Error::Invalid("smk: audio chunk format differs from its track".into()));
    }
    let st = usize::from(stereo);
    let trees = (0..1usize << (usize::from(bits16) + st)).map(|_| SmallTree::read(&mut b)).collect::<Result<Vec<_>>>()?;
    let mut pred = [0i32; 2];
    if bits16 {
        for i in (0..=st).rev() {
            let v = b.bits(16) as u16;
            pred[i] = i32::from(v.swap_bytes() as i16);
        }
        for p in pred.iter().take(st + 1) {
            out.push(*p as i16);
        }
        for i in st + 1..unp / 2 {
            let c = i & st;
            let lo = trees[2 * c].get(&mut b);
            let hi = trees[2 * c + 1].get(&mut b);
            pred[c] = pred[c].wrapping_add(i32::from((lo | hi << 8) as u16 as i16));
            out.push(pred[c] as i16);
        }
    } else {
        for i in (0..=st).rev() {
            pred[i] = b.bits(8) as i32;
        }
        let s8 = |v: i32| (i16::from(v as u8) - 128) << 8;
        for p in pred.iter().take(st + 1) {
            out.push(s8(*p));
        }
        for i in st + 1..unp {
            let c = i & st;
            pred[c] = pred[c].wrapping_add(i32::from(trees[c].get(&mut b) as u8 as i8));
            out.push(s8(pred[c]));
        }
    }
    Ok(())
}

/// Decodes the frames of a [`Smk`] in order.
pub struct Decoder<S: Borrow<Smk>> {
    smk: S,
    next: usize,
    /// The frame: `width × height` palette indices (kept between frames: skip blocks leave them).
    pub pixels: Vec<u8>,
    /// The palette of the frame (8-bit components).
    pub palette: [[u8; 3]; 256],
    trees: [BigTree; 4],
    /// Bits read / available of the last frame's video data (a whole stream is read up to its last byte).
    pub video_bits: (usize, usize),
}

/// What [`Decoder::next_frame`] returns besides the updated buffers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameInfo {
    /// The frame's number (0-based).
    pub index: usize,
    /// The frame carried a palette chunk (`SmackTag.NewPalette`).
    pub palette_changed: bool,
}

impl<S: Borrow<Smk>> Decoder<S> {
    fn new(smk: S) -> Self {
        let s: &Smk = smk.borrow();
        let (pixels, trees) = (vec![0; (s.width * s.height) as usize], s.trees.clone());
        Decoder { smk, next: 0, pixels, palette: [[0; 3]; 256], trees, video_bits: (0, 0) }
    }

    /// The file.
    pub fn smk(&self) -> &Smk {
        self.smk.borrow()
    }

    /// Frames still to come (the ring frame not counted).
    pub fn remaining(&self) -> usize {
        (self.smk().frames as usize).saturating_sub(self.next)
    }

    /// Decodes the next frame into [`Self::pixels`] / [`Self::palette`]; `None` after the last one.
    pub fn next_frame(&mut self) -> Result<Option<FrameInfo>> {
        let i = self.next;
        if i >= self.smk().frames as usize {
            return Ok(None);
        }
        self.next += 1;
        let smk: &Smk = self.smk.borrow();
        let (pal, _, video) = smk.parts(i)?;
        if let Some(p) = pal {
            palette_chunk(&mut self.palette, p);
        }
        let (w, h) = (smk.width as usize, smk.height as usize);
        self.video_bits = decode_video(&mut self.pixels, &mut self.trees, w, h, video);
        Ok(Some(FrameInfo { index: i, palette_changed: pal.is_some() }))
    }
}

/// Applies a palette chunk to `palette`.
fn palette_chunk(palette: &mut [[u8; 3]; 256], p: &[u8]) {
    let old = *palette;
    let (mut sz, mut k) = (0usize, 0usize);
    while sz < 256 && k < p.len() {
        let t = p[k];
        k += 1;
        if t & 0x80 != 0 {
            sz += usize::from(t & 0x7F) + 1;
        } else if t & 0x40 != 0 {
            let Some(&off) = p.get(k) else { break };
            k += 1;
            for c in old.iter().skip(usize::from(off)).take(usize::from(t & 0x3F) + 1) {
                if sz >= 256 {
                    break;
                }
                palette[sz] = *c;
                sz += 1;
            }
        } else {
            let (Some(&g), Some(&b)) = (p.get(k), p.get(k + 1)) else { break };
            k += 2;
            palette[sz] = [pal6(t), pal6(g), pal6(b)];
            sz += 1;
        }
    }
}

/// Decodes a frame's video data into `pixels`; returns the bits read and available.
fn decode_video(pixels: &mut [u8], trees: &mut [BigTree; 4], w: usize, h: usize, v: &[u8]) -> (usize, usize) {
    let bw = w / 4;
    let blocks = bw * (h / 4);
    for t in trees.iter_mut() {
        t.reset();
    }
    let [mmap, mclr, full, ty] = trees;
    let mut b = Bits::new(v);
    let mut blk = 0usize;
    while blk < blocks {
        let code = ty.get(&mut b);
        let mut run = RUNS[((code >> 2) & 0x3F) as usize];
        while run > 0 && blk < blocks {
            run -= 1;
            let o = (blk / bw) * 4 * w + (blk % bw) * 4;
            match code & 3 {
                0 => {
                    let clr = mclr.get(&mut b);
                    let mut map = mmap.get(&mut b);
                    let (hi, lo) = ((clr >> 8) as u8, clr as u8);
                    for r in 0..4 {
                        let row = &mut pixels[o + r * w..o + r * w + 4];
                        for px in row.iter_mut() {
                            *px = if map & 1 != 0 { hi } else { lo };
                            map >>= 1;
                        }
                    }
                }
                1 => {
                    for r in 0..4 {
                        let a = full.get(&mut b);
                        let c = full.get(&mut b);
                        let row = &mut pixels[o + r * w..o + r * w + 4];
                        row.copy_from_slice(&[c as u8, (c >> 8) as u8, a as u8, (a >> 8) as u8]);
                    }
                }
                2 => {}
                _ => {
                    let c = (code >> 8) as u8;
                    for r in 0..4 {
                        pixels[o + r * w..o + r * w + 4].fill(c);
                    }
                }
            }
            blk += 1;
        }
    }
    (b.pos, v.len() * 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_and_palette_scale() {
        assert_eq!((RUNS[0], RUNS[58], RUNS[59], RUNS[63]), (1, 59, 128, 2048));
        assert_eq!((pal6(0), pal6(1), pal6(16), pal6(48), pal6(63)), (0, 4, 65, 195, 255));
    }

    #[test]
    fn small_tree_and_bits() {
        // bit stream (LSB first): present 1, branch 1, leaf 0 + 0x41, leaf 0 + 0x42, terminator 0; codes "0" "1"
        let mut bits: Vec<u8> = vec![1, 1, 0];
        bits.extend((0..8).map(|i| (0x41 >> i) & 1));
        bits.push(0);
        bits.extend((0..8).map(|i| (0x42 >> i) & 1));
        bits.push(0);
        bits.extend([1, 0, 1]);
        let mut bytes = vec![0u8; bits.len().div_ceil(8)];
        for (i, &v) in bits.iter().enumerate() {
            bytes[i / 8] |= v << (i % 8);
        }
        let mut b = Bits::new(&bytes);
        let t = SmallTree::read(&mut b).unwrap();
        assert_eq!((t.get(&mut b), t.get(&mut b), t.get(&mut b)), (0x42, 0x41, 0x42));
        assert_eq!(SmallTree::default().get(&mut b), 0);
    }

    fn video(name: &str) -> Option<Smk> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../re/original/Video").join(name);
        Smk::parse(std::fs::read(p).ok()?).ok()
    }

    /// Every frame of the City loading animations and the first 40 frames of a cut-scene video decode, each frame's
    /// stream read to its last byte (a wrong tree or block rule would run short or past it); the audio tracks unpack.
    #[test]
    fn game_videos_decode_whole_streams() {
        for (name, n) in [("City640.smk", 20), ("City800.smk", 20), ("City1024.smk", 20), ("Cut/prison.smk", 40)] {
            let Some(s) = video(name) else { return };
            let mut d = s.decoder();
            let mut seen = 0;
            while seen < n {
                let Some(f) = d.next_frame().unwrap() else { break };
                let (used, have) = d.video_bits;
                assert!(used <= have && used + 8 > have.saturating_sub(24), "{name} frame {}: {used} of {have} bits", f.index);
                seen += 1;
            }
            assert_eq!(seen, n.min(s.frames as usize), "{name}");
            assert!(d.palette.iter().any(|c| *c != [0, 0, 0]), "{name}: a palette");
        }
        if let Some(s) = video("Cut/prison.smk") {
            let t = s.tracks[0].unwrap();
            assert_eq!((t.compressed, t.bits16, t.stereo, t.rate), (true, true, false, 11025));
            let a = s.audio(0).unwrap();
            // about the video's length
            let secs = a.len() as f64 / 11025.0;
            let want = f64::from(s.frames) * f64::from(s.frame_us) / 1e6;
            assert!((secs - want).abs() < 1.0, "{secs} s of sound for {want} s of video");
        }
    }

    fn fnv(h: &mut u64, b: &[u8]) {
        for &x in b {
            *h ^= u64::from(x);
            *h = h.wrapping_mul(0x100_0000_01b3);
        }
    }

    /// Per frame: FNV-1a 64 of the index buffer and of the palette, the palette flag (as the oracle prints them).
    fn frame_hashes(s: &Smk) -> Vec<(u64, u64, bool)> {
        let mut d = s.decoder();
        let mut v = Vec::new();
        while let Some(f) = d.next_frame().unwrap() {
            let (mut a, mut b) = (0xcbf2_9ce4_8422_2325u64, 0xcbf2_9ce4_8422_2325u64);
            fnv(&mut a, &d.pixels);
            fnv(&mut b, d.palette.as_flattened());
            v.push((a, b, f.palette_changed));
        }
        v
    }

    /// Run 35 J: every frame (index buffer and palette) of the selected game videos as the decoder DLL
    /// decodes them (tools/smk_oracle/smk_oracle.ps1, 32-bit PowerShell): the FNV-1a 64 of the oracle's lines
    /// "pixel hash, palette hash, NewPalette" folded over all frames.
    #[test]
    fn frames_match_smackw32() {
        let cases = [
            ("City640.smk", 20, 0x945f_a3f2_44fd_76b5u64, 0x24ec_a224_9db4_fecdu64),
            ("City800.smk", 20, 0xdc2c_5c14_9f17_f11b, 0x1186_9d42_afbc_1e8b),
            ("City1024.smk", 20, 0xb3b1_8e98_2fb7_9403, 0xa3a4_640e_5df2_7588),
            ("Cut/prison.smk", 114, 0xb739_01e5_e531_ef2b, 0x20ee_3d65_16e8_566d),
            ("Cut/INTRO.SMK", 1510, 0xcc9a_bfc3_e22f_6a27, 0xa2ae_4980_0669_309d),
            ("Cut/CREDITS.SMK", 927, 0x80a6_9197_c1fb_9325, 0x698a_68a4_0c88_9e27),
        ];
        let mut out = String::new();
        for (name, n, first, all) in cases {
            let Some(s) = video(name) else { return };
            let v = frame_hashes(&s);
            assert_eq!(v.len(), n, "{name}");
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for (i, &(a, b, p)) in v.iter().enumerate() {
                let line = format!("{i} {a:016x} {b:016x} {}
", u8::from(p));
                fnv(&mut h, line.as_bytes());
                out += &format!("{name} {line}");
            }
            let _ = std::fs::write(std::env::temp_dir().join("smk_frames.txt"), &out);
            assert_eq!(v[0].0, first, "{name} frame 0");
            assert_eq!(h, all, "{name}: all frames (per-frame lines in smk_frames.txt)");
        }
    }

    /// Run 35 J: the sound of every frame of track 1 as `SMACKW32.DLL`'s `SmackGetTrackData` unpacks it (the
    /// oracle's `-audio 1` lines "frame, length, FNV-1a 64 of the bytes" folded over all frames; the oracle finds the
    /// length by a 0xA5 fill, so trailing 0xA5 bytes are cut here too). prison / Intro are 16-bit; Credits
    /// 8-bit tracks.
    #[test]
    fn audio_matches_smackw32() {
        for (name, all, total) in [
            ("Cut/prison.smk", 0x22cd_2d50_ea2c_3b7du64, 167_734usize),
            ("Cut/INTRO.SMK", 0x62a3_c250_3a3d_88c8, 2_221_802),
            ("Cut/CREDITS.SMK", 0x78e6_c954_276f_d7e2, 511_510),
        ] {
            let Some(s) = video(name) else { return };
            let t = s.tracks[0].unwrap();
            let (mut h, mut sum) = (0xcbf2_9ce4_8422_2325u64, 0);
            for i in 0..s.frames as usize {
                let mut v = Vec::new();
                if let Some(a) = s.parts(i).unwrap().1[0] {
                    decode_audio(a, t, &mut v).unwrap();
                }
                let mut b: Vec<u8> = if t.bits16 { v.iter().flat_map(|x| x.to_le_bytes()).collect() } else { v.iter().map(|&x| ((x >> 8) + 128) as u8).collect() };
                while b.last() == Some(&0xA5) {
                    b.pop();
                }
                let mut fh = 0xcbf2_9ce4_8422_2325u64;
                fnv(&mut fh, &b);
                fnv(&mut h, format!("{i} {} {fh:016x}
", b.len()).as_bytes());
                sum += b.len();
            }
            assert_eq!((h, sum), (all, total), "{name}");
        }
    }

    #[test]
    fn rejects_bad_headers() {
        assert!(Smk::parse(vec![0; 50]).is_err());
        let mut h = vec![0u8; 104];
        h[..4].copy_from_slice(b"SMK3");
        assert!(Smk::parse(h.clone()).is_err());
        h[3] = b'2';
        assert!(Smk::parse(h).is_err(), "0x0 frames");
    }
}
