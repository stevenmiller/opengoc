// SPDX-License-Identifier: GPL-3.0-or-later
//! GDI text for the front end (run 36 G2). The original's front end draws every caption with GDI fonts made by
//! `Font_create` 0x646C90("Arial", deci-points, 96 dpi): `lfHeight` = -(deci-points * 96 / 720) truncated, normal
//! weight, `DEFAULT_QUALITY`. Its screen is 8 bits per pixel, where GDI draws no anti-aliasing, so the glyphs are
//! rasterized here with `NONANTIALIASED_QUALITY` into a 32-bit DIB and returned as a 0 / 1 mask. Windows' own Arial
//! is used (the 1998 Arial may differ by a pixel here and there).

use std::ffi::c_void;
use std::ptr::null_mut;

type HDC = *mut c_void;
type HGDIOBJ = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct TextMetricA {
    height: i32,
    ascent: i32,
    descent: i32,
    internal_leading: i32,
    external_leading: i32,
    ave_char_width: i32,
    max_char_width: i32,
    weight: i32,
    overhang: i32,
    digitized_aspect_x: i32,
    digitized_aspect_y: i32,
    first_char: u8,
    last_char: u8,
    default_char: u8,
    break_char: u8,
    italic: u8,
    underlined: u8,
    struck_out: u8,
    pitch_and_family: u8,
    char_set: u8,
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct Size {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontA(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32, underline: u32, strike: u32, charset: u32, out_prec: u32, clip_prec: u32, quality: u32, pitch: u32, face: *const u8) -> HGDIOBJ;
    fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(obj: HGDIOBJ) -> i32;
    fn GetTextMetricsA(hdc: HDC, tm: *mut TextMetricA) -> i32;
    fn GetTextExtentPoint32A(hdc: HDC, s: *const u8, n: i32, size: *mut Size) -> i32;
    fn CreateDIBSection(hdc: HDC, info: *const BitmapInfoHeader, usage: u32, bits: *mut *mut c_void, section: *mut c_void, offset: u32) -> HGDIOBJ;
    fn SetTextColor(hdc: HDC, c: u32) -> u32;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn TextOutA(hdc: HDC, x: i32, y: i32, s: *const u8, n: i32) -> i32;
    fn GdiFlush() -> i32;
}

/// One GDI font selected into its own memory DC.
pub struct GdiFont {
    dc: HDC,
    font: HGDIOBJ,
    old: HGDIOBJ,
    /// `tmHeight`, `tmAscent`, `tmAveCharWidth`, `tmExternalLeading`.
    pub height: i32,
    pub ascent: i32,
    pub ave_width: i32,
    pub external_leading: i32,
}

/// The game's strings are Windows-1252; chars above 0xFF become '?'.
fn bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect()
}

/// Windows' own Arial as a font file, for the sharp text's outlines.
pub fn font_file(bold: bool) -> Option<Vec<u8>> {
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
    std::fs::read(dir.join(if bold { "arialbd.ttf" } else { "arial.ttf" })).ok()
}

impl GdiFont {
    /// `Font_create` 0x646C90(face, `deci_points`, ...) at 96 dpi, normal weight.
    pub fn create(face: &str, deci_points: i32) -> Option<GdiFont> {
        Self::create_weight(face, deci_points, 0)
    }

    /// [`GdiFont::create`] with an `lfWeight` (0 = the default, 700 = bold).
    pub fn create_weight(face: &str, deci_points: i32, weight: i32) -> Option<GdiFont> {
        let lf_height = -(deci_points * 96 / 720);
        let mut name = face.as_bytes().to_vec();
        name.push(0);
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            // NONANTIALIASED_QUALITY = 3 (the 8-bit screen gets no smoothing); ANSI_CHARSET = 0
            let font = CreateFontA(lf_height, 0, 0, 0, weight, 0, 0, 0, 0, 0, 0, 3, 0, name.as_ptr());
            if font.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, font);
            let mut tm = TextMetricA::default();
            GetTextMetricsA(dc, &mut tm);
            Some(GdiFont { dc, font, old, height: tm.height, ascent: tm.ascent, ave_width: tm.ave_char_width, external_leading: tm.external_leading })
        }
    }

    /// `GetTextExtentPoint32A` width.
    pub fn width(&self, s: &str) -> i32 {
        let b = bytes(s);
        let mut sz = Size { cx: 0, cy: 0 };
        unsafe { GetTextExtentPoint32A(self.dc, b.as_ptr(), b.len() as i32, &mut sz) };
        sz.cx
    }

    /// The text drawn at (0, 0) (`TextOut`, transparent): (width, height = `tmHeight`, mask row by row, 1 = ink).
    pub fn render(&self, s: &str) -> (i32, i32, Vec<u8>) {
        let b = bytes(s);
        let (w, h) = (self.width(s).max(1) + 2, self.height.max(1));
        let info = BitmapInfoHeader { size: 40, width: w, height: -h, planes: 1, bit_count: 32, compression: 0, size_image: 0, x_ppm: 0, y_ppm: 0, clr_used: 0, clr_important: 0 };
        let mut bits: *mut c_void = null_mut();
        let mut mask = vec![0u8; (w * h) as usize];
        unsafe {
            let bmp = CreateDIBSection(self.dc, &info, 0, &mut bits, null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                return (w, h, mask);
            }
            let prev = SelectObject(self.dc, bmp);
            SetTextColor(self.dc, 0x00FF_FFFF);
            SetBkMode(self.dc, 1);
            TextOutA(self.dc, 0, 0, b.as_ptr(), b.len() as i32);
            GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
            for (m, p) in mask.iter_mut().zip(px) {
                *m = u8::from(p & 0x00FF_FFFF != 0);
            }
            SelectObject(self.dc, prev);
            DeleteObject(bmp);
        }
        (w, h, mask)
    }
}

impl Drop for GdiFont {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.font);
            DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arial 10 pt (lfHeight -13) as run 36 G measured it: tmAveCharWidth 6; Arial 8 pt is lfHeight -10.
    #[test]
    fn arial_metrics() {
        let f = GdiFont::create("Arial", 100).unwrap();
        assert_eq!(f.ave_width, 6);
        assert!(f.height >= 13 && f.height <= 16, "tmHeight {}", f.height);
        let (w, h, m) = f.render("Sample text");
        assert_eq!((w, h), (f.width("Sample text") + 2, f.height));
        assert!(m.iter().filter(|&&p| p == 1).count() > 50);
        // no grey: a 0 / 1 mask
        assert!(m.iter().all(|&p| p <= 1));
        let s = GdiFont::create("Arial", 80).unwrap();
        assert!(s.height < f.height);
        eprintln!("arial10 h {} asc {} ave {} el {}; arial8 h {} asc {} ave {}", f.height, f.ascent, f.ave_width, f.external_leading, s.height, s.ascent, s.ave_width);
    }
}
