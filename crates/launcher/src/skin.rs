// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher's look: the desk picture with its sheet of paper, and how the standard controls are painted on it.
//!
//! The controls stay ordinary Win32 controls, so the keyboard, the clipboard and screen readers work as before; only
//! their painting is ours. Each window has one [`Skin`]: the finished background as a bitmap, which the window and
//! every see-through control copy from. With Windows' high contrast setting on, nothing here is used: the controls
//! draw themselves in the player's own colours on a plain background.
//!
//! The state is kept outside the window's `App`, because Windows asks for painting while that is being changed.

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

use crate::canvas::{self, Canvas};
use crate::desk::{Desk, MAIN};
use crate::layout::Rect;
use crate::win32::{GetProcAddress, LoadLibraryW};

type Handle = *mut c_void;

mod pictures {
    include!(concat!(env!("OUT_DIR"), "/pictures.rs"));
}
/// The approved title, a grey coverage mask (tools/ui_art/assets/title-opengoc.md).
const TITLE: &[u8] = include_bytes!("../../../tools/ui_art/assets/title-opengoc.png");

/// The colours on the sheet (`0xRRGGBB`).
pub const INK: u32 = 0x1F1A14;
pub const DIM: u32 = 0x463D2D;
pub const HEADING: u32 = 0x54421F;
pub const ALERT: u32 = 0x7C1D18;
const FIELD: u32 = 0xFBF6E8;
const FIELD_OFF: u32 = 0xDDD5C2;
const EDGE: u32 = 0x8A7D60;
const RULE: u32 = 0xA5966F;
const SELECTED: u32 = 0xE5D8B2;
const CHANGED: u32 = 0xF6DECF;
const COLUMN: u32 = 0xDDD0AD;
const PALE: u32 = 0x7F786A;
const GOLD: u32 = 0xD3AE62;
const CREAM: u32 = 0xFFF4D8;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RawRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RawPoint {
    x: i32,
    y: i32,
}

#[repr(C)]
struct PaintStruct {
    hdc: Handle,
    erase: i32,
    rect: RawRect,
    restore: i32,
    inc_update: i32,
    reserved: [u8; 32],
}

#[repr(C)]
struct Header {
    from: Handle,
    id: usize,
    code: u32,
}

#[repr(C)]
struct CustomDraw {
    header: Header,
    stage: u32,
    hdc: Handle,
    rect: RawRect,
    item: usize,
    state: u32,
    param: isize,
}

/// `NMLVCUSTOMDRAW` up to the fields used here.
#[repr(C)]
struct ListDraw {
    draw: CustomDraw,
    text: u32,
    back: u32,
    sub_item: i32,
}

#[repr(C)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    x_ppm: i32,
    y_ppm: i32,
    used: u32,
    important: u32,
    colour: u32,
}

#[repr(C)]
struct HighContrast {
    size: u32,
    flags: u32,
    scheme: *mut u16,
}

type SubclassProc = unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize;

#[link(name = "user32")]
extern "system" {
    fn BeginPaint(hwnd: Handle, ps: *mut PaintStruct) -> Handle;
    fn EndPaint(hwnd: Handle, ps: *const PaintStruct) -> i32;
    fn GetClientRect(hwnd: Handle, rect: *mut RawRect) -> i32;
    fn GetWindowRect(hwnd: Handle, rect: *mut RawRect) -> i32;
    fn ScreenToClient(hwnd: Handle, p: *mut RawPoint) -> i32;
    fn GetParent(hwnd: Handle) -> Handle;
    fn GetWindow(hwnd: Handle, which: u32) -> Handle;
    fn GetWindowLongW(hwnd: Handle, index: i32) -> i32;
    fn GetWindowTextW(hwnd: Handle, text: *mut u16, max: i32) -> i32;
    fn GetFocus() -> Handle;
    fn IsWindowEnabled(hwnd: Handle) -> i32;
    fn IsWindowVisible(hwnd: Handle) -> i32;
    fn SendMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
    fn InvalidateRect(hwnd: Handle, rect: *const RawRect, erase: i32) -> i32;
    fn DrawTextW(hdc: Handle, text: *const u16, len: i32, rect: *mut RawRect, format: u32) -> i32;
    fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, update: u32) -> i32;
    fn GetSysColor(index: i32) -> u32;
    fn GetSysColorBrush(index: i32) -> Handle;
    fn FillRect(hdc: Handle, rect: *const RawRect, brush: Handle) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: Handle) -> Handle;
    fn DeleteDC(hdc: Handle) -> i32;
    fn CreateDIBSection(hdc: Handle, info: *const BitmapInfo, usage: u32, bits: *mut *mut u32, section: Handle, offset: u32) -> Handle;
    fn SelectObject(hdc: Handle, obj: Handle) -> Handle;
    fn DeleteObject(obj: Handle) -> i32;
    fn BitBlt(to: Handle, x: i32, y: i32, w: i32, h: i32, from: Handle, sx: i32, sy: i32, op: u32) -> i32;
    fn CreatePatternBrush(bitmap: Handle) -> Handle;
    fn CreateSolidBrush(colour: u32) -> Handle;
    fn SetBrushOrgEx(hdc: Handle, x: i32, y: i32, old: *mut RawPoint) -> i32;
    fn SetBkMode(hdc: Handle, mode: i32) -> i32;
    fn SetBkColor(hdc: Handle, colour: u32) -> u32;
    fn SetTextColor(hdc: Handle, colour: u32) -> u32;
    fn ExcludeClipRect(hdc: Handle, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn GdiFlush() -> i32;
}

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(hwnd: Handle, proc_: SubclassProc, id: usize, data: usize) -> i32;
    fn DefSubclassProc(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
    fn ImageList_Create(w: i32, h: i32, flags: u32, count: i32, grow: i32) -> Handle;
    fn ImageList_Add(list: Handle, image: Handle, mask: Handle) -> i32;
    fn ImageList_Destroy(list: Handle) -> i32;
}

const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_ENABLE: u32 = 0x000A;
const WM_GETFONT: u32 = 0x0031;
const WM_NOTIFY: u32 = 0x004E;
const WM_COMMAND: u32 = 0x0111;
const WM_QUERYUISTATE: u32 = 0x0129;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_PRINTCLIENT: u32 = 0x0318;
const CB_SETCURSEL: u32 = 0x014E;
const CB_SHOWDROPDOWN: u32 = 0x014F;
const CB_GETDROPPEDSTATE: u32 = 0x0157;
const BM_GETCHECK: u32 = 0x00F0;
const LVM_SETBKCOLOR: u32 = 0x1001;
const LVM_SETIMAGELIST: u32 = 0x1003;
const LVM_GETHEADER: u32 = 0x101F;
const LVM_SETTEXTCOLOR: u32 = 0x1024;
const LVM_SETTEXTBKCOLOR: u32 = 0x1026;
const LVM_GETITEMSTATE: u32 = 0x102C;
const LVM_GETTOOLTIPS: u32 = 0x104E;
const TTM_SETTIPBKCOLOR: u32 = 0x0413;
const TTM_SETTIPTEXTCOLOR: u32 = 0x0414;
const LVIS_SELECTED: isize = 2;
const LVSIL_STATE: usize = 2;
const HDM_GETITEMW: u32 = 0x120B;
const HDM_GETITEMCOUNT: u32 = 0x1200;
const HDM_GETITEMRECT: u32 = 0x1207;
const NM_CUSTOMDRAW: u32 = (-12i32) as u32;
const PREPAINT: u32 = 1;
const POSTPAINT: u32 = 2;
const ITEM_PREPAINT: u32 = 0x0001_0001;
const DO_DEFAULT: isize = 0;
const NEW_FONT: isize = 2;
const SKIP_DEFAULT: isize = 4;
const NOTIFY_POSTPAINT: isize = 0x10;
const NOTIFY_ITEMS: isize = 0x20;
const CDIS_SELECTED: u32 = 0x01;
const CDIS_HOT: u32 = 0x40;
const DT_CENTER: u32 = 0x01;
const DT_VCENTER: u32 = 0x04;
const DT_SINGLELINE: u32 = 0x20;
const DT_END_ELLIPSIS: u32 = 0x8000;
const DT_NOPREFIX: u32 = 0x0800;
const DT_CALCRECT: u32 = 0x0400;
const SRCCOPY: u32 = 0x00CC_0020;
const TRANSPARENT: i32 = 1;
const OPAQUE: i32 = 2;
const GWL_STYLE: i32 = -16;
const GW_CHILD: u32 = 5;
const COLOR_WINDOW: i32 = 5;
const COLOR_WINDOWTEXT: i32 = 8;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// `0xRRGGBB` as GDI wants it.
fn gdi(c: u32) -> u32 {
    (c & 0xFF) << 16 | c & 0xFF00 | c >> 16
}

/// An address from a system library, or null where this Windows does not have it.
unsafe fn address(library: &str, name: &std::ffi::CStr) -> Handle {
    let module = LoadLibraryW(wide(library).as_ptr());
    if module.is_null() { null_mut() } else { GetProcAddress(module, name.as_ptr().cast()) }
}

/// Whether Windows' high contrast setting is on (then the launcher keeps the system's own look). Setting
/// `OPENGOC_LAUNCHER_PLAIN` asks for the same.
pub fn high_contrast() -> bool {
    if std::env::var_os("OPENGOC_LAUNCHER_PLAIN").is_some() {
        return true;
    }
    let mut hc = HighContrast { size: std::mem::size_of::<HighContrast>() as u32, flags: 0, scheme: null_mut() };
    // SAFETY: SPI_GETHIGHCONTRAST fills the structure whose size is given.
    unsafe { SystemParametersInfoW(0x0042, hc.size, (&mut hc as *mut HighContrast).cast(), 0) != 0 && hc.flags & 1 != 0 }
}

/// A 32-bit bitmap in its own drawing context.
struct Surface {
    dc: Handle,
    bitmap: Handle,
    old: Handle,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Surface {
    unsafe fn new(w: i32, h: i32) -> Option<Surface> {
        if w <= 0 || h <= 0 {
            return None;
        }
        let info = BitmapInfo { size: 40, width: w, height: -h, planes: 1, bits: 32, compression: 0, image_size: 0, x_ppm: 0, y_ppm: 0, used: 0, important: 0, colour: 0 };
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bitmap);
        Some(Surface { dc, bitmap, old, bits, w, h })
    }

    fn canvas(&mut self) -> Canvas<'_> {
        // SAFETY: the section holds w * h pixels for the life of the surface; GdiFlush finishes pending GDI drawing.
        unsafe {
            GdiFlush();
            Canvas { px: std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize), w: self.w, h: self.h }
        }
    }

    /// Writes one line and returns its width.
    unsafe fn text(&self, text: &[u16], r: Rect, font: Handle, colour: u32, format: u32) -> i32 {
        let old = SelectObject(self.dc, font);
        SetBkMode(self.dc, TRANSPARENT);
        SetTextColor(self.dc, gdi(colour));
        let mut rc = RawRect { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
        let n = text.iter().position(|c| *c == 0).unwrap_or(text.len()) as i32;
        DrawTextW(self.dc, text.as_ptr(), n, &mut rc, format | DT_VCENTER | DT_SINGLELINE);
        DrawTextW(self.dc, text.as_ptr(), n, &mut rc, format | DT_SINGLELINE | DT_CALCRECT);
        SelectObject(self.dc, old);
        rc.right - rc.left
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: the surface's own objects, released once.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// One window's finished background.
struct Skin {
    window: Handle,
    surface: Surface,
    brush: Handle,
}

impl Drop for Skin {
    fn drop(&mut self) {
        // SAFETY: the skin's own brush.
        unsafe { DeleteObject(self.brush) };
    }
}

/// What a window's background shows.
pub struct Scene<'a> {
    pub desk: &'a Desk,
    pub title: Rect,
    pub headings: &'a [(&'static str, Rect)],
    pub rules: &'a [Rect],
    /// The boxes around the text fields.
    pub fields: Vec<Rect>,
    pub heading_font: Handle,
    pub dpi: u32,
}

/// A decoded picture (`0xRRGGBB` rows).
struct Bitmap {
    w: usize,
    px: Vec<u32>,
}

thread_local! {
    static SKINS: RefCell<Vec<Skin>> = const { RefCell::new(Vec::new()) };
    static PLAIN: Cell<bool> = const { Cell::new(false) };
    static DPI: Cell<u32> = const { Cell::new(96) };
    static FIELD_BRUSH: Cell<Handle> = const { Cell::new(null_mut()) };
    static MAIN_DESK: OnceCell<Option<Bitmap>> = const { OnceCell::new() };
    static MODS_DESK: OnceCell<Option<Bitmap>> = const { OnceCell::new() };
    static TITLE_MASK: OnceCell<Option<Bitmap>> = const { OnceCell::new() };
}

/// Reads a JPEG or PNG with Windows' own decoder.
fn decode(data: &[u8]) -> Option<Bitmap> {
    #[repr(C)]
    struct Startup {
        version: u32,
        callback: Handle,
        no_thread: i32,
        no_codecs: i32,
    }
    #[repr(C)]
    struct Locked {
        w: u32,
        h: u32,
        stride: i32,
        format: i32,
        scan: *mut u32,
        reserved: usize,
    }
    const ARGB: i32 = 0x0026_200A;
    // SAFETY: the flat GDI+ interface, called with the documented signatures; every object is released below.
    unsafe {
        let get = |name| address("gdiplus.dll", name);
        let (start, stop, load, lock, unlock, free) = (get(c"GdiplusStartup"), get(c"GdiplusShutdown"), get(c"GdipCreateBitmapFromStream"),
            get(c"GdipBitmapLockBits"), get(c"GdipBitmapUnlockBits"), get(c"GdipDisposeImage"));
        let (width, height, stream) = (get(c"GdipGetImageWidth"), get(c"GdipGetImageHeight"), address("shlwapi.dll", c"SHCreateMemStream"));
        if [start, stop, load, lock, unlock, free, width, height, stream].iter().any(|p| p.is_null()) {
            return None;
        }
        type Size = unsafe extern "system" fn(Handle, *mut u32) -> i32;
        let start: unsafe extern "system" fn(*mut usize, *const Startup, Handle) -> i32 = std::mem::transmute(start);
        let stop: unsafe extern "system" fn(usize) = std::mem::transmute(stop);
        let load: unsafe extern "system" fn(Handle, *mut Handle) -> i32 = std::mem::transmute(load);
        let lock: unsafe extern "system" fn(Handle, *const [i32; 4], u32, i32, *mut Locked) -> i32 = std::mem::transmute(lock);
        let unlock: unsafe extern "system" fn(Handle, *mut Locked) -> i32 = std::mem::transmute(unlock);
        let free: unsafe extern "system" fn(Handle) -> i32 = std::mem::transmute(free);
        let (width, height): (Size, Size) = (std::mem::transmute::<Handle, Size>(width), std::mem::transmute::<Handle, Size>(height));
        let stream: unsafe extern "system" fn(*const u8, u32) -> Handle = std::mem::transmute(stream);

        let mut token = 0;
        if start(&mut token, &Startup { version: 1, callback: null_mut(), no_thread: 0, no_codecs: 0 }, null_mut()) != 0 {
            return None;
        }
        let source = stream(data.as_ptr(), data.len() as u32);
        let mut out = None;
        let mut image = null_mut();
        if !source.is_null() && load(source, &mut image) == 0 {
            let (mut w, mut h) = (0, 0);
            width(image, &mut w);
            height(image, &mut h);
            let mut locked: Locked = std::mem::zeroed();
            if w > 0 && h > 0 && lock(image, &[0, 0, w as i32, h as i32], 1, ARGB, &mut locked) == 0 {
                let mut px = Vec::with_capacity((w * h) as usize);
                for y in 0..h as isize {
                    let row = locked.scan.cast::<u8>().offset(y * locked.stride as isize).cast::<u32>();
                    px.extend(std::slice::from_raw_parts(row, w as usize).iter().map(|p| p & 0xFF_FFFF));
                }
                unlock(image, &mut locked);
                out = Some(Bitmap { w: w as usize, px });
            }
            free(image);
        }
        if !source.is_null() {
            // IUnknown::Release is the third entry of every COM object's table.
            let table = *source.cast::<*const Handle>();
            let release: unsafe extern "system" fn(Handle) -> u32 = std::mem::transmute(*table.add(2));
            release(source);
        }
        stop(token);
        out
    }
}

/// Whether this build carries the rendered desk (the self-test says so).
pub fn has_pictures() -> bool {
    pictures::DESK.is_some() && pictures::DESK_MODS.is_some()
}

/// The background of a build without the pictures: wood, a leather blotter and the sheet, in plain colours.
fn plain_desk(c: &mut Canvas, desk: &Desk, u: f32) {
    let (w, h, p) = (c.w as f32, c.h as f32, box4(desk.paper));
    c.fill([-1.0, -1.0, w + 1.0, h + 1.0], 0.0, 0x74452A, 0x4C2A18);
    let blotter = [p[0] - 14.0 * u, p[1] - 14.0 * u, p[2] + 14.0 * u, p[3] + 14.0 * u];
    c.shadow(blotter, 4.0 * u, 14.0 * u, 0.6);
    c.fill(blotter, 4.0 * u, 0x46463A, 0x33342B);
    c.stroke([blotter[0] + 5.0 * u, blotter[1] + 5.0 * u, blotter[2] - 5.0 * u, blotter[3] - 5.0 * u], 2.0 * u, u, GOLD);
    c.shadow(p, 1.0, 8.0 * u, 0.5);
    c.fill(p, 1.0, 0xDCD2BF, 0xCFC4AE);
}

fn box4(r: Rect) -> canvas::Box4 {
    [r.x as f32, r.y as f32, r.right() as f32, r.bottom() as f32]
}

fn unit() -> f32 {
    DPI.with(Cell::get) as f32 / 96.0
}

/// Draws a window's background afresh (its size, DPI or layout changed). Call it before the controls are redrawn.
pub fn rebuild(window: Handle, scene: &Scene) {
    PLAIN.with(|p| p.set(high_contrast()));
    DPI.with(|d| d.set(scene.dpi));
    let (w, h) = scene.desk.size;
    let u = scene.dpi as f32 / 96.0;
    // SAFETY: new GDI objects owned by the surface; the font is alive.
    let Some(mut surface) = (unsafe { Surface::new(w, h) }) else { return };
    let plain = PLAIN.with(Cell::get);
    if plain {
        // SAFETY: a system colour.
        let (back, line) = unsafe { (gdi(GetSysColor(COLOR_WINDOW)), gdi(GetSysColor(COLOR_WINDOWTEXT))) };
        let mut c = surface.canvas();
        c.px.fill(back);
        for r in scene.rules {
            c.fill(box4(*r), 0.0, line, line);
        }
        for f in &scene.fields {
            c.stroke(box4(*f), 0.0, u, line);
        }
    } else {
        let main = scene.desk.picture == MAIN;
        let (cache, data) = if main { (&MAIN_DESK, pictures::DESK) } else { (&MODS_DESK, pictures::DESK_MODS) };
        cache.with(|slot| {
            let mut c = surface.canvas();
            match slot.get_or_init(|| data.and_then(decode)) {
                Some(b) => {
                    // the file has two pixels for each of the picture's logical ones
                    let k = b.w as f64 / scene.desk.picture.w;
                    let xs: Vec<f64> = (0..=w).map(|x| scene.desk.source_x(f64::from(x)) * k).collect();
                    let ys: Vec<f64> = (0..=h).map(|y| scene.desk.source_y(f64::from(y)) * k).collect();
                    c.px.copy_from_slice(&canvas::scale(&b.px, b.w, &xs, &ys));
                }
                None => plain_desk(&mut c, scene.desk, u),
            }
        });
        title(&mut surface.canvas(), scene.title);
        let mut c = surface.canvas();
        for r in scene.rules {
            c.fill(box4(*r), 0.0, RULE, RULE);
        }
        for f in &scene.fields {
            let r = box4(*f);
            c.fill(r, 2.0 * u, FIELD, FIELD);
            c.stroke(r, 2.0 * u, u.max(1.0), EDGE);
        }
    }
    let ink = if plain { gdi(unsafe { GetSysColor(COLOR_WINDOWTEXT) }) } else { HEADING };
    for (text, r) in scene.headings {
        // SAFETY: the surface's own context and a live font.
        unsafe { surface.text(&wide(text), *r, scene.heading_font, ink, 0) };
    }
    // SAFETY: a brush from the finished bitmap; the old skin of this window is released.
    unsafe {
        GdiFlush();
        let brush = CreatePatternBrush(surface.bitmap);
        SKINS.with(|s| {
            let mut s = s.borrow_mut();
            s.retain(|k| k.window != window);
            s.push(Skin { window, surface, brush });
        });
        if FIELD_BRUSH.with(Cell::get).is_null() {
            FIELD_BRUSH.with(|b| b.set(CreateSolidBrush(gdi(FIELD))));
        }
    }
}

/// The OpenGOC title in ivory with a soft shadow, as on the game's main menu.
fn title(c: &mut Canvas, r: Rect) {
    if r.w <= 0 {
        return;
    }
    TITLE_MASK.with(|slot| {
        let Some(b) = slot.get_or_init(|| decode(TITLE)) else { return };
        let (w, h) = (r.w as usize, r.h as usize);
        let small = canvas::scale(&b.px, b.w, &canvas::even(b.w, w), &canvas::even(b.px.len() / b.w, h));
        let cover: Vec<f32> = small.iter().map(|p| (p & 0xFF) as f32 / 255.0).collect();
        let pad = r.h / 8;
        let mw = r.w + 2 * pad;
        let mut shadow = vec![0f32; (mw * (r.h + 2 * pad)) as usize];
        for y in 0..h {
            let at = (y + pad as usize) * mw as usize + pad as usize;
            shadow[at..at + w].copy_from_slice(&cover[y * w..(y + 1) * w]);
        }
        canvas::blur(&mut shadow, mw as usize, (r.h as usize / 34).max(1));
        c.mask(&shadow, mw, r.x - pad + r.h / 30, r.y - pad + r.h / 22, 0x050402, 0.9);
        c.mask(&cover, r.w, r.x, r.y, 0xFFF8DF, 1.0);
    });
}

/// Forgets a window that is being destroyed.
pub fn forget(window: Handle) {
    SKINS.with(|s| s.borrow_mut().retain(|k| k.window != window));
}

fn with_skin<R>(window: Handle, f: impl FnOnce(&Skin) -> R) -> Option<R> {
    SKINS.with(|s| s.try_borrow().ok()?.iter().find(|k| k.window == window).map(f))
}

/// The window's own painting: WM_PAINT, WM_ERASEBKGND and WM_PRINTCLIENT. `None`: not this message, or no skin yet.
///
/// # Safety
/// Call it from the window's procedure with the message's own parameters.
pub unsafe fn window_message(window: Handle, msg: u32, wp: usize) -> Option<isize> {
    let copy = |hdc: Handle| with_skin(window, |k| BitBlt(hdc, 0, 0, k.surface.w, k.surface.h, k.surface.dc, 0, 0, SRCCOPY));
    match msg {
        WM_ERASEBKGND => with_skin(window, |_| 1),
        WM_PRINTCLIENT => copy(wp as Handle).map(|_| 0),
        WM_PAINT => {
            with_skin(window, |_| ())?;
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(window, &mut ps);
            copy(hdc);
            EndPaint(window, &ps);
            Some(0)
        }
        _ => None,
    }
}

/// Where a control sits in its window.
unsafe fn place(window: Handle, control: Handle) -> Rect {
    let mut rc = RawRect::default();
    GetWindowRect(control, &mut rc);
    let mut p = RawPoint { x: rc.left, y: rc.top };
    ScreenToClient(window, &mut p);
    Rect { x: p.x, y: p.y, w: rc.right - rc.left, h: rc.bottom - rc.top }
}

/// The colours of a label (WM_CTLCOLORSTATIC, WM_CTLCOLORBTN): its text in `colour` on the picture behind it.
///
/// # Safety
/// `hdc` and `control` come from the message.
pub unsafe fn label(window: Handle, control: Handle, hdc: Handle, colour: u32) -> Option<isize> {
    if PLAIN.with(Cell::get) {
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, GetSysColor(COLOR_WINDOWTEXT));
        return Some(GetSysColorBrush(COLOR_WINDOW) as isize);
    }
    with_skin(window, |k| {
        let r = place(window, control);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, gdi(colour));
        SetBrushOrgEx(hdc, -r.x, -r.y, null_mut());
        k.brush as isize
    })
}

/// The colours of a text field or an open list (WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX).
///
/// # Safety
/// `hdc` comes from the message.
pub unsafe fn field(hdc: Handle) -> Option<isize> {
    let brush = FIELD_BRUSH.with(Cell::get);
    if PLAIN.with(Cell::get) || brush.is_null() {
        return None;
    }
    SetBkMode(hdc, OPAQUE);
    SetBkColor(hdc, gdi(FIELD));
    SetTextColor(hdc, gdi(INK));
    Some(brush as isize)
}

unsafe fn control_text(control: Handle) -> Vec<u16> {
    let mut text = vec![0u16; 512];
    GetWindowTextW(control, text.as_mut_ptr(), 512);
    text
}

/// Whether the focus mark should show (Windows hides it until the keyboard is used).
unsafe fn focus_shows(control: Handle) -> bool {
    GetFocus() == control && SendMessageW(control, WM_QUERYUISTATE, 0, 0) & 1 == 0
}

fn tick_box(c: &mut Canvas, r: canvas::Box4, u: f32, check: usize, state: u32) {
    let back = if state & CDIS_SELECTED != 0 { SELECTED } else { FIELD };
    c.fill(r, 2.0 * u, back, back);
    c.stroke(r, 2.0 * u, u.max(1.0) * if state & CDIS_HOT != 0 { 1.6 } else { 1.0 }, 0x5F533B);
    let s = r[2] - r[0];
    match check {
        1 => {
            let at = |x: f32, y: f32| (r[0] + s * x, r[1] + s * y);
            c.line(at(0.23, 0.52), at(0.42, 0.72), 2.2 * u, ALERT);
            c.line(at(0.42, 0.72), at(0.78, 0.28), 2.2 * u, ALERT);
        }
        // mixed: some fixes changed
        2 => c.fill([r[0] + s * 0.27, r[1] + s * 0.27, r[2] - s * 0.27, r[3] - s * 0.27], u, ALERT, ALERT),
        _ => {}
    }
}

/// Paints a push button or a check box (its NM_CUSTOMDRAW). `play` picks the red Play button.
///
/// # Safety
/// `lp` is the notification's own parameter.
pub unsafe fn button(window: Handle, lp: isize, play: bool) -> isize {
    let Some(cd) = (lp as *const CustomDraw).as_ref() else { return DO_DEFAULT };
    if cd.stage != PREPAINT || PLAIN.with(Cell::get) {
        return DO_DEFAULT;
    }
    let control = cd.header.from;
    let r = place(window, control);
    let Some(mut s) = Surface::new(r.w, r.h) else { return DO_DEFAULT };
    if with_skin(window, |k| BitBlt(s.dc, 0, 0, r.w, r.h, k.surface.dc, r.x, r.y, SRCCOPY)).is_none() {
        return DO_DEFAULT;
    }
    let u = unit();
    let (w, h) = (r.w as f32, r.h as f32);
    let font = SendMessageW(control, WM_GETFONT, 0, 0) as Handle;
    let text = control_text(control);
    let enabled = IsWindowEnabled(control) != 0;
    let focus = focus_shows(control);
    let style = GetWindowLongW(control, GWL_STYLE);
    let tab = style & 0x1000 != 0; // BS_PUSHLIKE: a checkable page button
    if !tab && matches!(style & 0xF, 2 | 3 | 5 | 6) {
        let side = (17.0 * u).round();
        let top = ((h - side) / 2.0).floor();
        let check = SendMessageW(control, BM_GETCHECK, 0, 0) as usize;
        tick_box(&mut s.canvas(), [0.0, top, side, top + side], u, check, cd.state);
        let left = (25.0 * u) as i32;
        let area = Rect { x: left, y: 0, w: r.w - left, h: r.h };
        let wide = s.text(&text, area, font, if enabled { INK } else { PALE }, DT_END_ELLIPSIS);
        if focus {
            let end = (left + wide) as f32 + 4.0 * u;
            s.canvas().stroke([left as f32 - 4.0 * u, 0.5, end.min(w - 0.5), h - 0.5], 2.0 * u, u.max(1.0), HEADING);
        }
    } else {
        let selected = tab && SendMessageW(control, BM_GETCHECK, 0, 0) != 0;
        let down = enabled && (selected || cd.state & CDIS_SELECTED != 0);
        let hot = enabled && cd.state & CDIS_HOT != 0;
        let edge = [1.0 * u, 0.0, w - 1.0 * u, h - 2.0 * u];
        let (top, bottom, rim, ink) = match (play, enabled) {
            (_, true) if selected => (0xF5E8CD, 0xE5D2AC, HEADING, HEADING),
            (true, true) if down => (0x6A1512, 0x7D1B17, GOLD, CREAM),
            (true, true) if hot => (0xB5342C, 0x7A1915, GOLD, CREAM),
            (true, true) => (0xA02C25, 0x6A1512, GOLD, CREAM),
            (_, false) => (0xCFC9BC, 0xBDB6A8, 0x9C9484, PALE),
            (_, true) if down => (0xB4AFA8, 0xC9C5BF, 0x57524B, INK),
            (_, true) if hot => (0xEBE8E3, 0xCDC9C2, 0x57524B, INK),
            _ => (0xDCD9D4, 0xBFBBB5, 0x6B665E, INK),
        };
        let mut c = s.canvas();
        if enabled && !down {
            c.shadow([edge[0], edge[1] + 1.5 * u, edge[2], edge[3] + 1.0 * u], 3.0 * u, 2.0 * u, 0.45);
        }
        c.fill(edge, 3.0 * u, top, bottom);
        c.stroke(edge, 3.0 * u, u.max(1.0), rim);
        let inside = |d: f32| [edge[0] + d * u, edge[1] + d * u, edge[2] - d * u, edge[3] - d * u];
        if play && enabled {
            c.stroke(inside(3.0), 2.0 * u, u.max(1.0), canvas::mix(top, GOLD, 0.55));
        } else if !down && enabled {
            c.fill([edge[0] + 3.0 * u, edge[1] + u, edge[2] - 3.0 * u, edge[1] + 2.0 * u], 0.0, 0xF3F1EC, 0xF3F1EC);
        }
        if focus {
            c.stroke(inside(if play { 5.0 } else { 3.0 }), 2.0 * u, 1.5 * u, if play { CREAM } else { HEADING });
        }
        let shift = if down { u.round() as i32 } else { 0 };
        s.text(&text, Rect { x: 0, y: shift, w: r.w, h: edge[3] as i32 }, font, ink, DT_CENTER);
    }
    GdiFlush();
    BitBlt(cd.hdc, 0, 0, r.w, r.h, s.dc, 0, 0, SRCCOPY);
    SKIP_DEFAULT
}

/// Paints a closed choice list (a combo box): our frame and arrow around its text.
unsafe fn combo(control: Handle, hdc: Handle) {
    let window = GetParent(control);
    let r = place(window, control);
    let Some(mut s) = Surface::new(r.w, r.h) else { return };
    with_skin(window, |k| BitBlt(s.dc, 0, 0, r.w, r.h, k.surface.dc, r.x, r.y, SRCCOPY));
    let u = unit();
    let (w, h) = (r.w as f32, r.h as f32);
    let enabled = IsWindowEnabled(control) != 0;
    let child = GetWindow(control, GW_CHILD);
    let focus = GetFocus() == control || (!child.is_null() && GetFocus() == child);
    let mut c = s.canvas();
    let back = if enabled { FIELD } else { FIELD_OFF };
    c.fill([0.0, 0.0, w, h], 2.0 * u, back, back);
    c.stroke([0.0, 0.0, w, h], 2.0 * u, u.max(1.0) * if focus { 2.0 } else { 1.0 }, if focus { HEADING } else { EDGE });
    let (x, y) = (w - 14.0 * u, h / 2.0);
    c.line((x - 4.0 * u, y - 2.0 * u), (x, y + 2.0 * u), 1.4 * u, HEADING);
    c.line((x, y + 2.0 * u), (x + 4.0 * u, y - 2.0 * u), 1.4 * u, HEADING);
    // A list-only box shows its choice itself; the other kind has a text field inside.
    if child.is_null() || IsWindowVisible(child) == 0 {
        let area = Rect { x: (8.0 * u) as i32, y: 0, w: r.w - (30.0 * u) as i32, h: r.h };
        s.text(&control_text(control), area, SendMessageW(control, WM_GETFONT, 0, 0) as Handle, if enabled { INK } else { PALE }, DT_END_ELLIPSIS | DT_NOPREFIX);
    } else {
        let e = place(control, child);
        ExcludeClipRect(hdc, e.x, e.y, e.right(), e.bottom());
    }
    GdiFlush();
    BitBlt(hdc, 0, 0, r.w, r.h, s.dc, 0, 0, SRCCOPY);
}

unsafe extern "system" fn combo_proc(hwnd: Handle, msg: u32, wp: usize, lp: isize, _id: usize, _data: usize) -> isize {
    if PLAIN.with(Cell::get) {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    match msg {
        WM_ERASEBKGND => 1,
        WM_PRINTCLIENT => {
            combo(hwnd, wp as Handle);
            0
        }
        WM_PAINT => {
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            combo(hwnd, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        // The box paints some changes at once by itself: follow with ours.
        WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE | WM_COMMAND | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED | CB_SETCURSEL | CB_SHOWDROPDOWN => {
            let result = DefSubclassProc(hwnd, msg, wp, lp);
            if SendMessageW(hwnd, CB_GETDROPPEDSTATE, 0, 0) == 0 || msg != WM_COMMAND {
                InvalidateRect(hwnd, null(), 0);
            }
            result
        }
        _ => DefSubclassProc(hwnd, msg, wp, lp),
    }
}

/// Paints a combo box in the sheet's style from now on.
///
/// # Safety
/// `control` is a live combo box of this thread.
pub unsafe fn style_combo(control: Handle) {
    SetWindowSubclass(control, combo_proc, 1, 0);
}

#[repr(C)]
struct HeaderItem {
    mask: u32,
    width: i32,
    text: *mut u16,
    bitmap: Handle,
    max: i32,
    format: i32,
    param: isize,
    image: i32,
    order: i32,
    kind: u32,
    filter: Handle,
    state: u32,
}

/// The column titles, on the sheet's own tan.
unsafe fn column(cd: &CustomDraw) -> isize {
    let header = cd.header.from;
    match cd.stage {
        PREPAINT => NOTIFY_ITEMS | NOTIFY_POSTPAINT,
        ITEM_PREPAINT => {
            let mut text = vec![0u16; 128];
            let mut item: HeaderItem = std::mem::zeroed();
            (item.mask, item.text, item.max) = (2, text.as_mut_ptr(), 127);
            SendMessageW(header, HDM_GETITEMW, cd.item, &mut item as *mut HeaderItem as isize);
            let (w, h) = (cd.rect.right - cd.rect.left, cd.rect.bottom - cd.rect.top);
            let Some(mut s) = Surface::new(w, h) else { return DO_DEFAULT };
            let u = unit();
            let (fw, fh) = (w as f32, h as f32);
            let mut c = s.canvas();
            c.px.fill(COLUMN);
            c.fill([0.0, fh - u, fw, fh], 0.0, EDGE, EDGE);
            c.fill([fw - u, fh * 0.2, fw, fh * 0.8], 0.0, RULE, RULE);
            let area = Rect { x: (8.0 * u) as i32, y: 0, w: w - (12.0 * u) as i32, h };
            s.text(&text, area, SendMessageW(header, WM_GETFONT, 0, 0) as Handle, HEADING, DT_END_ELLIPSIS);
            GdiFlush();
            BitBlt(cd.hdc, cd.rect.left, cd.rect.top, w, h, s.dc, 0, 0, SRCCOPY);
            SKIP_DEFAULT
        }
        POSTPAINT => {
            // the strip after the last column
            let mut all = RawRect::default();
            GetClientRect(header, &mut all);
            let count = SendMessageW(header, HDM_GETITEMCOUNT, 0, 0);
            let mut last = RawRect::default();
            SendMessageW(header, HDM_GETITEMRECT, (count - 1).max(0) as usize, &mut last as *mut RawRect as isize);
            all.left = last.right;
            if all.left < all.right {
                let brush = CreateSolidBrush(gdi(COLUMN));
                FillRect(cd.hdc, &all, brush);
                DeleteObject(brush);
            }
            DO_DEFAULT
        }
        _ => DO_DEFAULT,
    }
}

// The list's tooltip also sends NM_CUSTOMDRAW. Painting it as a column covers its text with the header background.
fn is_header_draw(notice: &Header, header: Handle) -> bool {
    notice.code == NM_CUSTOMDRAW && !header.is_null() && notice.from == header
}

unsafe extern "system" fn list_proc(hwnd: Handle, msg: u32, wp: usize, lp: isize, _id: usize, header: usize) -> isize {
    if msg == WM_NOTIFY && !PLAIN.with(Cell::get) {
        if (lp as *const Header).as_ref().is_some_and(|h| is_header_draw(h, header as Handle)) {
            return column(&*(lp as *const CustomDraw));
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Gives a list view the sheet's colours, column titles and tick boxes (again after a DPI change).
///
/// # Safety
/// `control` is a live list view of this thread with check boxes.
pub unsafe fn style_list(control: Handle, dpi: u32) {
    if high_contrast() {
        PLAIN.with(|p| p.set(true));
        return;
    }
    let header = SendMessageW(control, LVM_GETHEADER, 0, 0);
    SetWindowSubclass(control, list_proc, 1, header as usize);
    let tip = SendMessageW(control, LVM_GETTOOLTIPS, 0, 0) as Handle;
    if !tip.is_null() {
        // The themed tooltip ignores custom colours. Keep native text and placement, but use the sheet's palette.
        type SetWindowTheme = unsafe extern "system" fn(Handle, *const u16, *const u16) -> i32;
        static SET_THEME: std::sync::OnceLock<Option<SetWindowTheme>> = std::sync::OnceLock::new();
        if let Some(set) = SET_THEME.get_or_init(|| {
            let p = address("uxtheme.dll", c"SetWindowTheme");
            (!p.is_null()).then(|| std::mem::transmute::<Handle, SetWindowTheme>(p))
        }) {
            set(tip, [0].as_ptr(), [0].as_ptr());
        }
        SendMessageW(tip, TTM_SETTIPBKCOLOR, gdi(COLUMN) as usize, 0);
        SendMessageW(tip, TTM_SETTIPTEXTCOLOR, gdi(INK) as usize, 0);
    }
    for (msg, colour) in [(LVM_SETBKCOLOR, FIELD), (LVM_SETTEXTBKCOLOR, FIELD), (LVM_SETTEXTCOLOR, INK)] {
        SendMessageW(control, msg, 0, gdi(colour) as isize);
    }
    let u = dpi as f32 / 96.0;
    let side = (16.0 * u).round() as i32;
    let images = ImageList_Create(side, side, 0x20, 2, 0);
    if images.is_null() {
        return;
    }
    for check in 0..2 {
        if let Some(mut s) = Surface::new(side, side) {
            let mut c = s.canvas();
            c.px.fill(FIELD);
            tick_box(&mut c, [0.0, 0.0, side as f32, side as f32], u, check, 0);
            c.px.iter_mut().for_each(|p| *p |= 0xFF00_0000);
            // An image list copies the picture; it may not be selected anywhere at that moment.
            SelectObject(s.dc, s.old);
            ImageList_Add(images, s.bitmap, null_mut());
            SelectObject(s.dc, s.bitmap);
        }
    }
    let old = SendMessageW(control, LVM_SETIMAGELIST, LVSIL_STATE, images as isize) as Handle;
    if !old.is_null() && old != images {
        ImageList_Destroy(old);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RowStyle {
    Normal,
    Heading,
    Changed,
}

/// A list row's colours (NM_CUSTOMDRAW). The tan selection takes precedence over the changed-row tint.
///
/// # Safety
/// `lp` is the notification's own parameter; `heading_font` is a live font when the list has headings.
pub unsafe fn list_row(lp: isize, styles: &[RowStyle], heading_font: Handle) -> isize {
    let Some(ld) = (lp as *mut ListDraw).as_mut() else { return DO_DEFAULT };
    match ld.draw.stage {
        PREPAINT => NOTIFY_ITEMS,
        ITEM_PREPAINT => {
            let plain = PLAIN.with(Cell::get);
            let style = styles.get(ld.draw.item).copied().unwrap_or(RowStyle::Normal);
            if !plain {
                let on = SendMessageW(ld.draw.header.from, LVM_GETITEMSTATE, ld.draw.item, LVIS_SELECTED) & LVIS_SELECTED != 0;
                ld.draw.state &= !CDIS_SELECTED;
                ld.back = gdi(if on { SELECTED } else if style == RowStyle::Changed { CHANGED } else { FIELD });
                ld.text = gdi(INK);
            }
            if style == RowStyle::Heading {
                SelectObject(ld.draw.hdc, heading_font);
                if !plain {
                    ld.text = gdi(ALERT);
                }
            }
            NEW_FONT
        }
        _ => DO_DEFAULT,
    }
}

/// Colours the window's title bar like the desk (Windows 11; elsewhere it stays as it is).
///
/// # Safety
/// `window` is a live top-level window.
pub unsafe fn style_caption(window: Handle) {
    let set = address("dwmapi.dll", c"DwmSetWindowAttribute");
    if set.is_null() || high_contrast() {
        return;
    }
    let set: unsafe extern "system" fn(Handle, u32, *const u32, u32) -> i32 = std::mem::transmute(set);
    for (what, value) in [(20, 1), (35, gdi(0x2C1C13)), (36, gdi(0xEADFC6))] {
        set(window, what, &value, 4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_header_paint_leaves_the_tooltip_to_windows() {
        let (mut column, mut tip) = (0u8, 0u8);
        let header = (&raw mut column).cast();
        let mut notice = Header { from: (&raw mut tip).cast(), id: 0, code: NM_CUSTOMDRAW };
        assert!(!is_header_draw(&notice, header));
        notice.from = header;
        assert!(is_header_draw(&notice, header));
    }

    #[test]
    fn the_title_and_any_embedded_picture_decode() {
        let title = decode(TITLE).expect("the title mask");
        assert_eq!((title.w, title.px.len()), (494, 494 * 187));
        assert!(title.px.iter().any(|p| *p == 0xFFFFFF) && title.px.iter().any(|p| *p == 0));
        for (data, picture) in [(pictures::DESK, MAIN), (pictures::DESK_MODS, crate::desk::MODS)] {
            if let Some(data) = data {
                let b = decode(data).expect("an embedded desk picture");
                assert_eq!((b.w as f64, (b.px.len() / b.w) as f64), (2.0 * picture.w, 2.0 * picture.h));
                // the sheet is where the layout expects it: light just inside its edges, the desk outside
                let at = |x: f64, y: f64| b.px[(y * 2.0) as usize * b.w + (x * 2.0) as usize] & 0xFF;
                let [l, t, r, m] = picture.paper;
                let (cx, cy) = ((l + r) / 2.0, (t + m) / 2.0);
                for (x, y) in [(l + 3.0, cy), (r - 3.0, cy), (cx, t + 3.0), (cx, m - 3.0)] {
                    assert!(at(x, y) > 150, "paper at {x}, {y}");
                }
                assert!(at(cx, t - 12.0) < 130 && at(cx, m + 16.0) < 130);
            }
        }
        assert!(decode(b"not a picture").is_none());
    }
}
