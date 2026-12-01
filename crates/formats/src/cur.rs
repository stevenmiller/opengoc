// SPDX-License-Identifier: GPL-3.0-or-later
//! Sequential little-endian reader shared by the tree-shaped loaders (people, vehicles, heads).

use crate::spr::Sprite;
use crate::{Error, Result};

#[cfg(test)]
thread_local! {
    /// Test-only: start offsets of every read, when set to `Some` (debugging aid for `save::objects` emulator comparisons).
    pub(crate) static TRACE: std::cell::RefCell<Option<Vec<usize>>> = const { std::cell::RefCell::new(None) };
}

pub(crate) struct Cur<'a> {
    pub(crate) d: &'a [u8],
    pub(crate) p: usize,
    pub(crate) what: &'static str,
    /// The Fan V2 layout's wide coordinates ([`crate::save::wide`] when the reader was made).
    pub(crate) wide: bool,
}

impl<'a> Cur<'a> {
    pub(crate) fn new(d: &'a [u8], what: &'static str) -> Self {
        Cur { d, p: 0, what, wide: crate::save::wide() }
    }
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        #[cfg(test)]
        TRACE.with(|t| if let Some(v) = t.borrow_mut().as_mut() { v.push(self.p) });
        let end = self.p.checked_add(n).filter(|&e| e <= self.d.len());
        let end = end.ok_or(Error::Truncated { what: self.what, need: self.p.saturating_add(n), have: self.d.len() })?;
        let s = &self.d[self.p..end];
        self.p = end;
        Ok(s)
    }
    pub(crate) fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    /// A tile coordinate: a byte in the original layouts, u16 in the Fan V2 layout ([`crate::save::wide`]).
    pub(crate) fn pos(&mut self) -> Result<u16> {
        if self.wide {
            self.u16()
        } else {
            Ok(u16::from(self.u8()?))
        }
    }
    /// [`Cur::pos`] of a field whose byte 0xFF means "none": 0xFFFF in memory ([`crate::save::POS_NONE`]).
    pub(crate) fn pos_none(&mut self) -> Result<u16> {
        if self.wide {
            self.u16()
        } else {
            Ok(crate::save::pos_from_byte(self.u8()?))
        }
    }
    pub(crate) fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }
    pub(crate) fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub(crate) fn u16s(&mut self, n: usize) -> Result<Vec<u16>> {
        (0..n).map(|_| self.u16()).collect()
    }
    pub(crate) fn u32s(&mut self, n: usize) -> Result<Vec<u32>> {
        (0..n).map(|_| self.u32()).collect()
    }
    /// `u32 n; n × u32`
    pub(crate) fn u32_list(&mut self) -> Result<Vec<u32>> {
        let n = self.count32()?;
        self.u32s(n)
    }
    /// A u32 element count, checked against the bytes left (each element is at least one byte).
    pub(crate) fn count32(&mut self) -> Result<usize> {
        let n = self.u32()? as usize;
        if n > self.d.len() - self.p {
            return Err(Error::Invalid(format!("{}: count {n} at byte {} is larger than the file", self.what, self.p - 4)));
        }
        Ok(n)
    }
    /// `u32 len; char[len]` (the stored text usually includes its NUL); returned without trailing NULs.
    pub(crate) fn string32(&mut self) -> Result<String> {
        let n = self.count32()?;
        let b = self.take(n)?;
        let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        Ok(String::from_utf8_lossy(&b[..end]).into_owned())
    }
    /// `count` sprites stored inline: the 16-byte `.spr` header (`w h x y frame_w frame_h` as i16, then a u32
    /// that the loaders ignore) immediately followed by the `w*h` pixels.
    pub(crate) fn inline_sprites(&mut self, count: usize) -> Result<Vec<Sprite>> {
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for i in 0..count {
            let (w, h, x, y, frame_w, frame_h) = (self.i16()?, self.i16()?, self.i16()?, self.i16()?, self.i16()?, self.i16()?);
            let _stale_offset = self.u32()?;
            if w < 0 || h < 0 {
                return Err(Error::Invalid(format!("{}: sprite {i} has size {w}x{h}", self.what)));
            }
            let pixels = self.take(w as usize * h as usize)?.to_vec();
            out.push(Sprite { w, h, x, y, frame_w, frame_h, pixels });
        }
        Ok(out)
    }
    pub(crate) fn done(&self) -> Result<()> {
        if self.p == self.d.len() {
            Ok(())
        } else {
            Err(Error::Invalid(format!("{}: {} bytes left over", self.what, self.d.len() - self.p)))
        }
    }
}
