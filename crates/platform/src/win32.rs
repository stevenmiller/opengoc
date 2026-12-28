// SPDX-License-Identifier: GPL-3.0-or-later
//! The only `unsafe` in the workspace: a minimal raw-Win32 window (user32/gdi32/kernel32 FFI, no crates).
//!
//! One window per thread. The window procedure cannot capture state, so it talks to the safe side through
//! two thread-locals: an event queue ([`Event`]s pushed by the window procedure, drained by
//! [`Window::poll_events`]) and the current 32-bit BGRA frame ([`Window::present`] stores it, `WM_PAINT`
//! scales it to the client area (crate::display: the scale mode Integer / Fit / Stretch, letterboxed) and
//! blits it with `StretchDIBits`). Alt+Enter / F11 toggle borderless fullscreen on the window's monitor,
//! Ctrl+F11 cycles the scale mode, Shift+F11 the sampling (sharp / smooth; in the Fan edition also the pixel-art
//! filter, crate::pixel_filter) ([`init_display`] keeps them between runs). The process is per-monitor DPI aware: the client area, the mouse and the scaling are in physical
//! pixels, so Windows never blurs the window by stretching it.

#![allow(clippy::upper_case_acronyms)]

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

type HWND = *mut c_void;
type HDC = *mut c_void;
type HINSTANCE = *mut c_void;
type HANDLE = *mut c_void;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: WNDPROC,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: HANDLE,
    h_cursor: HANDLE,
    hbr_background: HANDLE,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: HANDLE,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
    time: u32,
    pt: POINT,
    l_private: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WINDOWPLACEMENT {
    length: u32,
    flags: u32,
    show_cmd: u32,
    pt_min_position: POINT,
    pt_max_position: POINT,
    rc_normal_position: RECT,
}

#[repr(C)]
#[derive(Default)]
struct MONITORINFO {
    cb_size: u32,
    rc_monitor: RECT,
    rc_work: RECT,
    dw_flags: u32,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    f_erase: i32,
    rc_paint: RECT,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct BITMAPINFOHEADER {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BITMAPINFO {
    bmi_header: BITMAPINFOHEADER,
    bmi_colors: [u32; 1],
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, kind: u32) -> i32;
    fn GetKeyState(vk: i32) -> i16;
    fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HANDLE,
        inst: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    fn PeekMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32, remove: u32) -> i32;
    fn WaitMessage() -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(code: i32);
    fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> i32;
    fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: i32) -> i32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn LoadCursorW(inst: HINSTANCE, name: *const u16) -> HANDLE;
    fn LoadIconW(inst: HINSTANCE, name: *const u16) -> HANDLE;
    fn AdjustWindowRectEx(rect: *mut RECT, style: u32, menu: i32, ex_style: u32) -> i32;
    fn SetWindowTextW(hwnd: HWND, text: *const u16) -> i32;
    fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    #[cfg(test)]
    fn IsIconic(hwnd: HWND) -> i32;
    fn SetCursor(cursor: HANDLE) -> HANDLE;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
    fn SetWindowLongW(hwnd: HWND, index: i32, value: i32) -> i32;
    #[cfg(test)]
    fn GetWindowLongW(hwnd: HWND, index: i32) -> i32;
    fn GetWindowPlacement(hwnd: HWND, wp: *mut WINDOWPLACEMENT) -> i32;
    fn SetWindowPlacement(hwnd: HWND, wp: *const WINDOWPLACEMENT) -> i32;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn MonitorFromWindow(hwnd: HWND, flags: u32) -> HANDLE;
    fn MonitorFromPoint(pt: POINT, flags: u32) -> HANDLE;
    fn GetMonitorInfoW(monitor: HANDLE, info: *mut MONITORINFO) -> i32;
    fn GetCursorPos(p: *mut POINT) -> i32;
    fn ScreenToClient(hwnd: HWND, p: *mut POINT) -> i32;
    fn GetForegroundWindow() -> HWND;
    fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
    fn SetProcessDPIAware() -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(
        hdc: HDC,
        x_dest: i32,
        y_dest: i32,
        w_dest: i32,
        h_dest: i32,
        x_src: i32,
        y_src: i32,
        w_src: i32,
        h_src: i32,
        bits: *const c_void,
        info: *const BITMAPINFO,
        usage: u32,
        rop: u32,
    ) -> i32;
    fn PatBlt(hdc: HDC, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn GetProcAddress(module: HINSTANCE, name: *const u8) -> *mut c_void;
    fn GetTickCount() -> u32;
    fn GetLocalTime(t: *mut [u16; 8]);
    fn Sleep(ms: u32);
}

#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
    fn timeEndPeriod(ms: u32) -> u32;
}

/// 1 ms timer resolution while it lives (`Sleep` otherwise rounds up to the 15.6 ms system tick, too
/// coarse for smooth animation).
pub struct TimerResolution;

impl TimerResolution {
    pub fn new() -> TimerResolution {
        // SAFETY: no pointers involved; paired with timeEndPeriod in Drop.
        unsafe { timeBeginPeriod(1) };
        TimerResolution
    }
}

impl Drop for TimerResolution {
    fn drop(&mut self) {
        // SAFETY: matches the timeBeginPeriod(1) of new().
        unsafe { timeEndPeriod(1) };
    }
}

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const GWL_STYLE: i32 = -16;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_NOOWNERZORDER: u32 = 0x0200;
const VK_RETURN: usize = 0x0D;
const VK_F11: usize = 0x7A;
const CW_USEDEFAULT: i32 = 0x8000_0000_u32 as i32;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const SW_SHOW: i32 = 5;
const PM_REMOVE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_SIZE: u32 = 0x0005;
const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_SHOWWINDOW: u32 = 0x0018;
const SIZE_MINIMIZED: usize = 1;
const WM_ACTIVATEAPP: u32 = 0x001C;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const WM_SYSCHAR: u32 = 0x0106;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEMOVE: u32 = 0x0200;
const MK_SHIFT: usize = 0x0004;
const WM_CHAR: u32 = 0x0102;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_SETCURSOR: u32 = 0x0020;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_SIZING: u32 = 0x0214;
const WM_DPICHANGED: u32 = 0x02E0;
const SWP_NOACTIVATE: u32 = 0x0010;
const HTCLIENT: isize = 1;
const WM_QUIT: u32 = 0x0012;
const IDC_ARROW: usize = 32512;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;
const BLACKNESS: u32 = 0x0000_0042;
const BI_RGB: u32 = 0;

/// What the window procedure reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// `WM_KEYDOWN` (with auto-repeat): the virtual-key code, | [`crate::KEY_CTRL`] while Ctrl is held.
    Key(u32),
    /// `WM_LBUTTONDOWN` / `WM_RBUTTONDOWN`: client x, y and whether it is the right button.
    Click(i32, i32, bool),
    /// `WM_MOUSEMOVE` / button down / up (before the `Click` of a press): client x, y and the buttons
    /// held (bit 0 left, bit 1 right), for a polled mouse.
    Mouse(i32, i32, u8),
    /// `WM_LBUTTONUP`: client x, y and whether Shift was held (MK_SHIFT).
    Release(i32, i32, bool),
    /// `WM_MBUTTONDOWN` / `WM_MBUTTONUP`: client x, y and whether the button went down (the street-camera
    /// mod's drag; the original has no middle-button use).
    Middle(i32, i32, bool),
    /// `WM_MOUSEMOVE`: client x, y.
    Move(i32, i32),
    /// `WM_CHAR`: a typed character (for text entry).
    Char(u32),
    /// `WM_MOUSEWHEEL`: client x, y of the pointer and the wheel turn (120 per notch, > 0 away from the user).
    /// Only reported after [`Window::enable_wheel`] (the map editor); the game never turns it on, so its windows
    /// leave the message to `DefWindowProcW` as before.
    Wheel(i32, i32, i32),
    /// `WM_SIZE`: the new client size.
    Resized(u32, u32),
    /// The window lost (`false`: `WM_ACTIVATEAPP` off, or `WM_SIZE` minimised) or got back (`true`:
    /// `WM_ACTIVATEAPP` on) the focus; only changes are reported. The original's fullscreen window is minimised when
    /// it loses the focus, and its `WndProc` 0x69F1E0 acts on `WM_SIZE` `SIZE_MINIMIZED` (docs/systems/ui.md "Focus").
    Focus(bool),
    /// `WM_CLOSE` (the close box, Alt+F4) while [`Window::ask_before_close`] is on (the map editor): the window stays
    /// open and the program decides; dropping the [`Window`] closes it. The game never turns it on, so its windows
    /// close at once as before.
    CloseRequested,
    /// `WM_DESTROY`: the window is gone.
    Closed,
}

/// The key of the cached scaled frame: frame generation, shown width and height, sampling.
type ScaledKey = (u64, i32, i32, crate::display::Sampling);

struct Frame {
    bgra: Vec<u32>,
    w: u32,
    h: u32,
    /// Where this (cropped) frame's top-left lies in the program's full frame, and whether it is a crop
    /// ([`Window::set_view`]); the whole frame: (0, 0, false).
    ox: i32,
    oy: i32,
    cropped: bool,
    /// The sharp text to draw over the scaled frame.
    text: Option<crate::sharptext::Overlay>,
}

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static FRAME: RefCell<Frame> = const { RefCell::new(Frame { bgra: Vec::new(), w: 0, h: 0, ox: 0, oy: 0, cropped: false, text: None }) };
    /// The view set by [`Window::set_view`]: the part of the next frames the window shows.
    static VIEW: Cell<Option<(i32, i32, i32, i32)>> = const { Cell::new(None) };
    /// Bumped by every `present`: the key of the cached scaled frame.
    static FRAME_GEN: Cell<u64> = const { Cell::new(0) };
    /// The last scaled frame: (frame generation, width, height, sampling), and its picture with the sharp text (empty
    /// without any: the presenter's own picture is shown).
    static SCALED: RefCell<(ScaledKey, Vec<u32>)> = const { RefCell::new(((u64::MAX, 0, 0, crate::display::Sampling::Sharp), Vec::new())) };
    /// The resampler / pixel-art filter (tables and buffers kept between frames).
    static SCALER: RefCell<Option<crate::display::Presenter>> = const { RefCell::new(None) };
    /// The display settings: scale mode, sampling, fullscreen ([`init_display`], the F11 keys).
    static SETTINGS: Cell<crate::display::Settings> = Cell::new(crate::display::Settings::default());
    /// The registry key (under HKEY_CURRENT_USER) the F11 keys store the settings in ([`init_display`]); none: not kept.
    static STORE_KEY: Cell<Option<&'static str>> = const { Cell::new(None) };
    /// Mouse presses that began on a black bar (not reported).
    static GATE: Cell<crate::display::ButtonGate> = Cell::new(crate::display::ButtonGate::default());
    /// Size of the window-size snapping unit (the frame size given to `Window::create`).
    static UNIT: Cell<(i32, i32)> = const { Cell::new((640, 480)) };
    /// Fullscreen: the windowed placement to restore.
    static FULLSCREEN: Cell<Option<WINDOWPLACEMENT>> = const { Cell::new(None) };
    /// The window as the user left it when the last window of this thread was destroyed (position, size, maximised):
    /// the next window (the game opens one per screen) takes it instead of the default size.
    static LAST_PLACE: Cell<Option<WINDOWPLACEMENT>> = const { Cell::new(None) };
    /// Show the system arrow over the client area (no drawn game pointer).
    static SYSTEM_CURSOR: Cell<bool> = const { Cell::new(false) };
    /// Alt went down with no other key since (a lone Alt tap can open a menu bar).
    static ALT_TAP: Cell<bool> = const { Cell::new(false) };
    /// Report [`Event::Wheel`] ([`Window::enable_wheel`]); off by default.
    static WHEEL: Cell<bool> = const { Cell::new(false) };
    /// Report `WM_CLOSE` as [`Event::CloseRequested`] instead of closing ([`Window::ask_before_close`]); off by default.
    static ASK_CLOSE: Cell<bool> = const { Cell::new(false) };
    /// The focus last reported by [`Event::Focus`] (a new window starts with it).
    static FOCUSED: Cell<bool> = const { Cell::new(true) };
}

/// [`Event::Focus`] when the focus changed.
fn focus(on: bool) {
    if FOCUSED.with(|f| f.replace(on)) != on {
        push(Event::Focus(on));
    }
}

fn trace_window(event: &str, hwnd: HWND) {
    if std::env::var_os("OPENGOC_WINDOW_TRACE").is_some() {
        eprintln!("[window] {event} hwnd={hwnd:p}");
    }
}

fn push(e: Event) {
    EVENTS.with(|q| q.borrow_mut().push(e));
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Show a modal error dialog without requiring a console.
pub fn message_box(title: &str, message: &str) {
    const MB_OK: u32 = 0x0000_0000;
    const MB_ICONERROR: u32 = 0x0000_0010;
    let title = wide(title);
    let message = wide(message);
    trace_window("MessageBoxW begin (owner=NULL)", null_mut());
    // SAFETY: both strings are NUL-terminated for the duration of the synchronous Win32 call.
    unsafe { MessageBoxW(null_mut(), message.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
    trace_window("MessageBoxW end (owner=NULL)", null_mut());
}

const STYLE: u32 = WS_OVERLAPPEDWINDOW;

/// Outer window size minus client size for [`STYLE`].
fn frame_extra() -> (i32, i32) {
    let mut r = RECT::default();
    // SAFETY: `r` is a valid, writable RECT.
    unsafe { AdjustWindowRectEx(&mut r, STYLE, 0, 0) };
    (r.right - r.left, r.bottom - r.top)
}

/// The window's border size now (outer minus client; frame_extra() if that fails).
///
/// SAFETY (caller): `hwnd` is a live window of this thread.
unsafe fn border(hwnd: HWND) -> (i32, i32) {
    let (mut w, mut c) = (RECT::default(), RECT::default());
    if GetWindowRect(hwnd, &mut w) == 0 || GetClientRect(hwnd, &mut c) == 0 {
        return frame_extra();
    }
    ((w.right - w.left) - (c.right - c.left), (w.bottom - w.top) - (c.bottom - c.top))
}

/// `WM_SIZING` in the Integer scale mode: make the client area a whole multiple of the snap unit, moving the
/// dragged edge(s). `(ex, ey)`: the window's border size.
fn snap_sizing(edge: usize, r: &mut RECT, (ex, ey): (i32, i32)) {
    let (uw, uh) = UNIT.with(|u| u.get());
    let (cw, ch) = (r.right - r.left - ex, r.bottom - r.top - ey);
    let kx = ((cw + uw / 2) / uw).max(1);
    let ky = ((ch + uh / 2) / uh).max(1);
    // WMSZ_LEFT 1, RIGHT 2, TOP 3, TOPLEFT 4, TOPRIGHT 5, BOTTOM 6, BOTTOMLEFT 7, BOTTOMRIGHT 8.
    let k = match edge {
        1 | 2 => kx,
        3 | 6 => ky,
        _ => kx.max(ky),
    };
    let (w, h) = (k * uw + ex, k * uh + ey);
    if matches!(edge, 1 | 4 | 7) {
        r.left = r.right - w;
    } else {
        r.right = r.left + w;
    }
    if matches!(edge, 3..=5) {
        r.top = r.bottom - h;
    } else {
        r.bottom = r.top + h;
    }
}

/// The client-area layout of the frame now (crate::display::layout).
fn current_layout(client: RECT) -> crate::display::Layout {
    let mode = SETTINGS.with(|s| s.get().mode);
    let (fw, fh, cropped) = FRAME.with(|f| {
        let f = f.borrow();
        if f.w > 0 { (f.w as i32, f.h as i32, f.cropped) } else { let u = UNIT.with(|u| u.get()); (u.0, u.1, false) }
    });
    let (cw, ch) = (client.right - client.left, client.bottom - client.top);
    if cropped {
        crate::display::view_layout(cw, ch, fw, fh, mode)
    } else {
        crate::display::layout(cw, ch, fw, fh, mode)
    }
}

/// Scale the stored frame into its layout in the client area; black around it.
///
/// SAFETY (caller): `hdc` is the paint DC of the window from `BeginPaint`, `client` its client rect.
unsafe fn paint(hdc: HDC, client: RECT) {
    let l = current_layout(client);
    let mut shown = false;
    FRAME.with(|f| {
        let f = f.borrow();
        let (w, h) = (f.w as i32, f.h as i32);
        if w <= 0 || h <= 0 || f.bgra.len() != (w * h) as usize {
            return;
        }
        SCALED.with(|sc| {
            let mut sc = sc.borrow_mut();
            let sampling = SETTINGS.with(|s| s.get().sampling());
            let key = (FRAME_GEN.with(|g| g.get()), l.w, l.h, sampling);
            // run 79 o: the presenter's own picture is blitted (no copy of it per frame); scaled again only for a
            // new frame, size or sampling
            SCALER.with(|r| {
                let mut r = r.borrow_mut();
                let p = r.get_or_insert_with(Default::default);
                let (kept, texted) = &mut *sc;
                let mut px: &[u32] = if *kept != key {
                    *kept = key;
                    let px = p.present(&f.bgra, w as usize, h as usize, l.w as usize, l.h as usize, sampling);
                    // on a copy: the presenter works on from its own picture
                    texted.clear();
                    if let Some(t) = &f.text {
                        texted.extend_from_slice(px);
                        t.paint(texted, l.w, l.h, (f.ox, f.oy, w, h));
                    }
                    px
                } else {
                    p.last()
                };
                if !texted.is_empty() {
                    px = texted;
                }
                let bmi = BITMAPINFO {
                    bmi_header: BITMAPINFOHEADER {
                        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        bi_width: l.w,
                        bi_height: -l.h, // negative: top-down rows
                        bi_planes: 1,
                        bi_bit_count: 32,
                        bi_compression: BI_RGB,
                        bi_size_image: 0,
                        bi_x_pels_per_meter: 0,
                        bi_y_pels_per_meter: 0,
                        bi_clr_used: 0,
                        bi_clr_important: 0,
                    },
                    bmi_colors: [0],
                };
                if px.len() == (l.w * l.h) as usize {
                    // SAFETY: the buffer holds l.w*l.h 32-bit pixels as the header describes and outlives the call.
                    StretchDIBits(hdc, l.x, l.y, l.w, l.h, 0, 0, l.w, l.h, px.as_ptr() as *const c_void, &bmi, DIB_RGB_COLORS, SRCCOPY);
                    shown = true;
                }
            });
        });
    });
    let (cw, ch) = (client.right, client.bottom);
    if !shown {
        PatBlt(hdc, 0, 0, cw, ch, BLACKNESS);
        return;
    }
    // Black borders: above, below, left, right of the frame.
    PatBlt(hdc, 0, 0, cw, l.y, BLACKNESS);
    PatBlt(hdc, 0, l.y + l.h, cw, ch - (l.y + l.h), BLACKNESS);
    PatBlt(hdc, 0, l.y, l.x, l.h, BLACKNESS);
    PatBlt(hdc, l.x + l.w, l.y, cw - (l.x + l.w), l.h, BLACKNESS);
}

/// The `show_cmd` a kept placement is reused with: maximised (3) stays, everything else (normal, minimised,
/// hidden) comes back as a normal shown window (1).
fn reuse_show_cmd(show_cmd: u32) -> u32 {
    if show_cmd == 3 {
        3
    } else {
        1
    }
}

/// Borderless fullscreen on the window's monitor, or back to the saved window.
///
/// SAFETY (caller): `hwnd` is a live window of this thread.
unsafe fn set_fullscreen(hwnd: HWND, on: bool) {
    match (on, FULLSCREEN.with(|f| f.get())) {
        (true, None) => {
            trace_window("set_fullscreen on", hwnd);
            let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let mut mi = MONITORINFO { cb_size: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetWindowPlacement(hwnd, &mut wp) == 0 || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
                return;
            }
            FULLSCREEN.with(|f| f.set(Some(wp)));
            let r = mi.rc_monitor;
            SetWindowLongW(hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as i32);
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        }
        (false, Some(wp)) => {
            trace_window("set_fullscreen off", hwnd);
            FULLSCREEN.with(|f| f.set(None));
            SetWindowLongW(hwnd, GWL_STYLE, (STYLE | WS_VISIBLE) as i32);
            SetWindowPlacement(hwnd, &wp);
            SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        }
        _ => {}
    }
    let now = FULLSCREEN.with(|f| f.get().is_some());
    SETTINGS.with(|s| s.set(crate::display::Settings { fullscreen: now, ..s.get() }));
    InvalidateRect(hwnd, null(), 0);
}

/// Change the settings from a key: repaint and store them (when [`init_display`] gave a key).
///
/// SAFETY (caller): `hwnd` is a live window of this thread.
unsafe fn display_key(hwnd: HWND, f: impl FnOnce(&mut crate::display::Settings)) {
    let mut s = SETTINGS.with(|c| c.get());
    f(&mut s);
    SETTINGS.with(|c| c.set(s));
    store_settings();
    InvalidateRect(hwnd, null(), 0);
}

/// Write the settings to the [`init_display`] key, if any.
fn store_settings() {
    if let Some(key) = STORE_KEY.with(|k| k.get()) {
        let s = SETTINGS.with(|c| c.get());
        if !crate::registry::write_dwords(key, &s.values()) {
            eprintln!("display settings: could not write HKEY_CURRENT_USER\\{key}");
        }
    }
}

/// Whether client point (x, y) of `hwnd` is on the shown frame (not on a black bar).
///
/// SAFETY (caller): `hwnd` is a live window of this thread.
unsafe fn on_frame(hwnd: HWND, x: i32, y: i32) -> bool {
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    crate::display::inside(current_layout(client), x, y)
}

/// The address of a user32 function, or null where this Windows has none.
///
/// SAFETY (caller): `name` ends with a NUL byte.
unsafe fn user32_proc(name: &[u8]) -> *mut c_void {
    let user32 = wide("user32.dll");
    let m = GetModuleHandleW(user32.as_ptr());
    if m.is_null() {
        null_mut()
    } else {
        GetProcAddress(m, name.as_ptr())
    }
}

/// Per-monitor DPI awareness (V2 where Windows 10 1703+ has it, else system aware), once per process before the
/// first window.
fn dpi_aware() {
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| {
        // SAFETY: NUL-terminated name; the address, when found, is `SetProcessDpiAwarenessContext(
        // DPI_AWARENESS_CONTEXT) -> BOOL` (the context is a pseudo handle, -4 = PER_MONITOR_AWARE_V2), called
        // with that signature.
        unsafe {
            let p = user32_proc(b"SetProcessDpiAwarenessContext\0");
            let ok = !p.is_null() && {
                let f: unsafe extern "system" fn(isize) -> i32 = std::mem::transmute(p);
                f(-4) != 0
            };
            if !ok {
                SetProcessDPIAware();
            }
        }
    });
}

/// The window's DPI (96 = 100 %; 96 where Windows has no `GetDpiForWindow`).
///
/// SAFETY (caller): `hwnd` is a live window.
unsafe fn window_dpi(hwnd: HWND) -> u32 {
    let p = user32_proc(b"GetDpiForWindow\0");
    if p.is_null() {
        return 96;
    }
    // SAFETY: the address is `GetDpiForWindow(HWND) -> UINT`.
    let f: unsafe extern "system" fn(HWND) -> u32 = std::mem::transmute(p);
    match f(hwnd) {
        0 => 96,
        d => d,
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client);
            if !hdc.is_null() {
                paint(hdc, client);
            }
            EndPaint(hwnd, &ps);
            0
        }
        // The frame (plus black borders) covers the whole client area: no background erase, no flicker.
        WM_ERASEBKGND => 1,
        // F11: fullscreen on / off; Ctrl+F11 the next scale mode; Shift+F11 the next sampling (sharp / smooth, Fan: / pixel-art). Never
        // reported to the program.
        WM_KEYDOWN if wp == VK_F11 => {
            ALT_TAP.with(|t| t.set(false));
            if lp & (1 << 30) == 0 {
                if GetKeyState(0x11) < 0 {
                    display_key(hwnd, |s| s.mode = s.mode.next());
                } else if GetKeyState(0x10) < 0 {
                    display_key(hwnd, |s| s.next_sampling());
                } else {
                    set_fullscreen(hwnd, FULLSCREEN.with(|f| f.get().is_none()));
                    store_settings();
                }
            }
            0
        }
        WM_KEYDOWN => {
            ALT_TAP.with(|t| t.set(false));
            let ctrl = GetKeyState(0x11) < 0;
            let shift = GetKeyState(0x10) < 0;
            // the in-game keys are key positions in the original (DirectInput key table 0x8FCC10 by scan code, e.g.
            // the help key 0x35 `DIK_SLASH`, Space `DAT_008FCC49`): the typing block reports its US-layout codes on
            // any layout (`crate::key_by_position`); text entry stays with WM_CHAR (the layout's characters)
            let (scan, ext) = ((lp >> 16) & 0xFF, lp & (1 << 24) != 0);
            let vk = crate::key_by_position(scan as u32, ext, wp as u32);
            let repeat = if lp & (1 << 30) != 0 { crate::KEY_REPEAT } else { 0 };
            push(Event::Key(vk | if ctrl { crate::KEY_CTRL } else { 0 } | if shift { crate::KEY_SHIFT } else { 0 } | repeat));
            0
        }
        // F10 comes as a system key (it would open the window menu): pass it on as a normal key.
        WM_SYSKEYDOWN if wp == 0x79 => {
            push(Event::Key(0x79));
            0
        }
        // Alt + letter → | KEY_ALT; a lone Alt tap (down and up, no other key) → KEY_ALT | 0x12.
        // Alt+Enter: fullscreen on / off; never reported as a lone-Alt tap.
        WM_SYSKEYDOWN if wp == VK_RETURN => {
            ALT_TAP.with(|t| t.set(false));
            if lp & (1 << 30) == 0 {
                set_fullscreen(hwnd, FULLSCREEN.with(|f| f.get().is_none()));
                store_settings();
            }
            0
        }
        WM_SYSKEYDOWN if wp == 0x12 => {
            if lp & (1 << 30) == 0 {
                ALT_TAP.with(|t| t.set(true));
            }
            0
        }
        WM_SYSKEYDOWN if (0x41..=0x5A).contains(&wp) => {
            ALT_TAP.with(|t| t.set(false));
            push(Event::Key(wp as u32 | crate::KEY_ALT));
            0
        }
        WM_SYSKEYUP if wp == 0x12 => {
            if ALT_TAP.with(|t| t.replace(false)) {
                push(Event::Key(0x12 | crate::KEY_ALT));
            }
            0
        }
        WM_SYSCHAR => 0,
        // The middle button: only the street-camera mod uses it, so it is reported as its own event and never
        // captured as a Click (the game's own drags stay the left / right buttons').
        WM_MBUTTONDOWN | WM_MBUTTONUP => {
            let (x, y) = ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32);
            if on_frame(hwnd, x, y) {
                push(Event::Middle(x, y, msg == WM_MBUTTONDOWN));
            }
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32);
            // A press on a black bar is not reported (crate::display::ButtonGate): no Click, its button not held in
            // the Mouse events, no Release.
            let bit = match msg {
                WM_LBUTTONDOWN | WM_LBUTTONUP => 1,
                WM_RBUTTONDOWN | WM_RBUTTONUP => 2,
                _ => 0,
            };
            let mut gate = GATE.with(|g| g.get());
            let report = match msg {
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => gate.press(bit, on_frame(hwnd, x, y)),
                WM_LBUTTONUP | WM_RBUTTONUP => gate.release(bit),
                _ => true,
            };
            GATE.with(|g| g.set(gate));
            // MK_LBUTTON 1, MK_RBUTTON 2
            let raw = (wp & 3) as u8;
            push(Event::Mouse(x, y, gate.held(raw)));
            if msg == WM_LBUTTONUP && report {
                push(Event::Release(x, y, wp & MK_SHIFT != 0));
            } else if msg == WM_MOUSEMOVE {
                push(Event::Move(x, y));
            }
            if (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN) && report {
                SetCapture(hwnd);
                push(Event::Click(x, y, msg == WM_RBUTTONDOWN));
            } else if raw == 0 && msg != WM_MOUSEMOVE {
                ReleaseCapture();
            }
            0
        }
        // The game draws its own cursor: no system cursor over the client area unless asked for.
        // Over the black bars the system arrow shows (the game's own pointer is drawn only on the frame).
        WM_SETCURSOR if (lp & 0xFFFF) == HTCLIENT && !SYSTEM_CURSOR.with(|c| c.get()) => {
            let mut p = POINT::default();
            let bar = GetCursorPos(&mut p) != 0 && ScreenToClient(hwnd, &mut p) != 0 && !on_frame(hwnd, p.x, p.y);
            SetCursor(if bar { LoadCursorW(null_mut(), IDC_ARROW as *const u16) } else { null_mut() });
            1
        }
        WM_MOUSEWHEEL if WHEEL.with(|w| w.get()) => {
            // lParam holds screen coordinates; the delta is the high word of wParam (signed)
            let mut p = POINT { x: (lp & 0xFFFF) as u16 as i16 as i32, y: ((lp >> 16) & 0xFFFF) as u16 as i16 as i32 };
            ScreenToClient(hwnd, &mut p);
            if on_frame(hwnd, p.x, p.y) {
                push(Event::Wheel(p.x, p.y, ((wp >> 16) & 0xFFFF) as u16 as i16 as i32));
            }
            0
        }
        WM_CHAR => {
            push(Event::Char(wp as u32));
            0
        }
        WM_SHOWWINDOW => {
            trace_window(if wp != 0 { "WM_SHOWWINDOW shown" } else { "WM_SHOWWINDOW hidden" }, hwnd);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SETFOCUS => {
            trace_window("WM_SETFOCUS", hwnd);
            focus(true);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_KILLFOCUS => {
            trace_window("WM_KILLFOCUS", hwnd);
            focus(false);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SIZE => {
            if wp == SIZE_MINIMIZED {
                trace_window("WM_SIZE SIZE_MINIMIZED", hwnd);
                focus(false);
            }
            push(Event::Resized((lp & 0xFFFF) as u32, ((lp >> 16) & 0xFFFF) as u32));
            0
        }
        WM_ACTIVATEAPP => {
            ALT_TAP.with(|t| t.set(false));
            trace_window(if wp != 0 { "WM_ACTIVATEAPP active" } else { "WM_ACTIVATEAPP inactive" }, hwnd);
            focus(wp != 0);
            0
        }
        WM_SIZING => {
            // SAFETY: for WM_SIZING, lParam points to the window's drag RECT, writable by us.
            if let Some(r) = (lp as *mut RECT).as_mut() {
                if SETTINGS.with(|s| s.get().mode) == crate::display::ScaleMode::Integer {
                    snap_sizing(wp, r, border(hwnd));
                }
            }
            1
        }
        // Moved to a monitor with another DPI: take the size Windows suggests (not in fullscreen, which keeps the
        // monitor's rectangle).
        WM_DPICHANGED => {
            // SAFETY: for WM_DPICHANGED, lParam points to the suggested window RECT.
            if let (Some(r), None) = ((lp as *const RECT).as_ref(), FULLSCREEN.with(|f| f.get())) {
                SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            0
        }
        WM_CLOSE if ASK_CLOSE.with(|a| a.get()) => {
            push(Event::CloseRequested);
            0
        }
        WM_DESTROY => {
            trace_window("WM_DESTROY", hwnd);
            // keep the window as the user left it (fullscreen: the windowed placement it will return to)
            let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let kept = FULLSCREEN.with(|f| f.get());
            if kept.is_some() || GetWindowPlacement(hwnd, &mut wp) != 0 {
                let mut w = kept.unwrap_or(wp);
                w.show_cmd = reuse_show_cmd(w.show_cmd);
                LAST_PLACE.with(|p| p.set(Some(w)));
            }
            push(Event::Closed);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// A top-level window showing a 32-bit frame. Destroyed on drop.
pub struct Window {
    hwnd: HWND,
    alive: Cell<bool>,
}

impl Window {
    /// Create and show a resizable window for a `frame_w`×`frame_h` frame at `scale` × that size (`scale` 0 or 1:
    /// the size for the monitor's DPI and the scale mode, crate::display::initial_client, centred in the work
    /// area); in the Integer scale mode the client area snaps to whole multiples of the frame while dragging its
    /// border. `fullscreen` (or the display settings' fullscreen): start borderless fullscreen.
    pub fn create(title: &str, frame_w: u32, frame_h: u32, scale: u32, fullscreen: bool) -> Result<Window, String> {
        Self::create_with(title, frame_w, frame_h, scale, 1, fullscreen)
    }

    /// [`Window::create`] at the monitor's size for the DPI with a UI scale of `ui` on top (the game's Fan edition
    /// UI scale, run 72 a): the frame is sized as for a DPI `ui` times the monitor's (so `ui` = 2 at 100 % opens the
    /// frame at 2x when it fits the work area, crate::display::initial_client). `ui` 0 or 1: exactly `create(.., 1,
    /// ..)`.
    pub fn create_ui(title: &str, frame_w: u32, frame_h: u32, ui: u32, fullscreen: bool) -> Result<Window, String> {
        Self::create_with(title, frame_w, frame_h, 1, ui, fullscreen)
    }

    fn create_with(title: &str, frame_w: u32, frame_h: u32, scale: u32, ui: u32, fullscreen: bool) -> Result<Window, String> {
        Self::create_with_visibility(title, frame_w, frame_h, scale, ui, fullscreen, true)
    }

    fn create_with_visibility(title: &str, frame_w: u32, frame_h: u32, scale: u32, ui: u32, fullscreen: bool, show: bool) -> Result<Window, String> {
        dpi_aware();
        let (uw, uh) = (frame_w.max(1) as i32, frame_h.max(1) as i32);
        UNIT.with(|u| u.set((uw, uh)));
        let (client_w, client_h) = (uw as u32 * scale.max(1), uh as u32 * scale.max(1));
        let class = wide("GangstersRsWindow");
        let title = wide(title);
        // SAFETY: plain Win32 calls with valid, NUL-terminated strings that outlive them; the class
        // struct is fully initialised; `wnd_proc` has the WNDPROC signature.
        unsafe {
            let inst = GetModuleHandleW(null());
            // Classes belong to the process, not the creating thread. A later
            // window on another thread must reuse the registration as well.
            static CLASS: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
            CLASS.get_or_init(|| {
                let wc = WNDCLASSEXW {
                    cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    style: CS_HREDRAW | CS_VREDRAW,
                    lpfn_wnd_proc: wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: inst,
                    h_icon: LoadIconW(inst, 1usize as *const u16),
                    h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
                    hbr_background: null_mut(),
                    lpsz_menu_name: null(),
                    lpsz_class_name: class.as_ptr(),
                    h_icon_sm: LoadIconW(inst, 1usize as *const u16),
                };
                if RegisterClassExW(&wc) == 0 {
                    Err("RegisterClassExW failed".into())
                } else {
                    Ok(())
                }
            }).as_ref().map_err(Clone::clone)?;
            let (ex, ey) = frame_extra();
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                STYLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                client_w as i32 + ex,
                client_h as i32 + ey,
                null_mut(),
                null_mut(),
                inst,
                null_mut(),
            );
            if hwnd.is_null() {
                return Err("CreateWindowExW failed".into());
            }
            FOCUSED.with(|f| f.set(true));
            GATE.with(|g| g.set(Default::default()));
            let settings = SETTINGS.with(|s| s.get());
            // a stale fullscreen record from a destroyed window must not block the new window's fullscreen
            FULLSCREEN.with(|f| f.set(None));
            let reused = LAST_PLACE.with(|p| p.get());
            if let Some(wp) = reused {
                // a later window keeps the user's size, position and maximised state; the frame is scaled into it
                SetWindowPlacement(hwnd, &wp);
            } else if scale <= 1 {
                // the size for the monitor's DPI, inside its work area, centred on it
                let mut mi = MONITORINFO { cb_size: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
                    let (bx, by) = border(hwnd);
                    let wa = mi.rc_work;
                    let (aw, ah) = (wa.right - wa.left - bx, wa.bottom - wa.top - by);
                    let (cw, ch) = crate::display::initial_client(uw, uh, window_dpi(hwnd) * ui.max(1), aw, ah, settings.mode);
                    let (ow, oh) = (cw + bx, ch + by);
                    let x = wa.left + ((wa.right - wa.left - ow) / 2).max(0);
                    let y = wa.top + ((wa.bottom - wa.top - oh) / 2).max(0);
                    SetWindowPos(hwnd, null_mut(), x, y, ow, oh, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            trace_window(&format!("CreateWindowEx {}x{} fullscreen={}", uw, uh, fullscreen || settings.fullscreen), hwnd);
            if reused.is_none() && show {
                ShowWindow(hwnd, SW_SHOW);
                trace_window("ShowWindow SW_SHOW", hwnd);
            }
            if fullscreen || settings.fullscreen {
                set_fullscreen(hwnd, true);
            }
            UpdateWindow(hwnd);
            Ok(Window { hwnd, alive: Cell::new(true) })
        }
    }

    pub fn is_open(&self) -> bool {
        self.alive.get()
    }

    pub fn set_title(&self, title: &str) {
        if !self.is_open() {
            return;
        }
        let t = wide(title);
        // SAFETY: live window handle, NUL-terminated string.
        unsafe { SetWindowTextW(self.hwnd, t.as_ptr()) };
    }

    /// Show a `w`×`h` frame of 0x00RRGGBB pixels (BGRA bytes in memory; the unscaled screen), scaled to the
    /// client area, and repaint now.
    pub fn present(&self, bgra: Vec<u32>, w: u32, h: u32) {
        assert_eq!(bgra.len(), (w * h) as usize, "frame size");
        let view = crate::display::clamp_view(VIEW.with(|v| v.take()), w as i32, h as i32);
        FRAME.with(|f| {
            *f.borrow_mut() = match view {
                Some((vx, vy, vw, vh)) => {
                    let mut out = Vec::with_capacity((vw * vh) as usize);
                    for y in vy..vy + vh {
                        let a = (y * w as i32 + vx) as usize;
                        out.extend_from_slice(&bgra[a..a + vw as usize]);
                    }
                    Frame { bgra: out, w: vw as u32, h: vh as u32, ox: vx, oy: vy, cropped: true, text: None }
                }
                None => Frame { bgra, w, h, ox: 0, oy: 0, cropped: false, text: None },
            }
        });
        FRAME_GEN.with(|g| g.set(g.get().wrapping_add(1)));
        if self.is_open() {
            // SAFETY: live window handle. (The FRAME borrow above has ended: WM_PAINT may borrow it.)
            unsafe {
                InvalidateRect(self.hwnd, null(), 0);
                UpdateWindow(self.hwnd);
            }
        }
    }

    /// [`Window::present`] from a borrowed frame (run 79 o, the game's window loop): the frame (or the view's
    /// rectangle of it) is copied into the kept one, without a new buffer. A frame equal to the one shown, with the
    /// same view, changes nothing and repaints nothing (the window still shows it; a still organiser page or street
    /// cost the scaling and the blit of the whole client area every frame). Returns whether it was a new picture.
    pub fn present_px(&self, px: &[u32], w: u32, h: u32) -> bool {
        self.present_text(px, w, h, None)
    }

    /// [`Window::present_px`] with the frame's sharp text ([`crate::sharptext`]), drawn at the window's size over the
    /// scaled frame. A frame with the same pixels and other words is a new picture.
    pub fn present_text(&self, px: &[u32], w: u32, h: u32, text: Option<crate::sharptext::Overlay>) -> bool {
        assert_eq!(px.len(), (w * h) as usize, "frame size");
        let view = crate::display::clamp_view(VIEW.with(|v| v.take()), w as i32, h as i32);
        let (vx, vy, vw, vh) = view.unwrap_or((0, 0, w as i32, h as i32));
        let new = FRAME.with(|f| {
            let mut f = f.borrow_mut();
            let rows = || (vy..vy + vh).map(|y| &px[(y * w as i32 + vx) as usize..(y * w as i32 + vx + vw) as usize]);
            let same_place = (f.w, f.h, f.ox, f.oy, f.cropped) == (vw as u32, vh as u32, vx, vy, view.is_some()) && f.bgra.len() == (vw * vh) as usize;
            if same_place && f.text == text && f.bgra.chunks_exact(vw as usize).zip(rows()).all(|(a, b)| a == b) {
                return false;
            }
            f.bgra.clear();
            for r in rows() {
                f.bgra.extend_from_slice(r);
            }
            (f.w, f.h, f.ox, f.oy, f.cropped) = (vw as u32, vh as u32, vx, vy, view.is_some());
            f.text = text;
            true
        });
        if !new {
            return false;
        }
        FRAME_GEN.with(|g| g.set(g.get().wrapping_add(1)));
        if self.is_open() {
            // SAFETY: live window handle. (The FRAME borrow above has ended: WM_PAINT may borrow it.)
            unsafe {
                InvalidateRect(self.hwnd, null(), 0);
                UpdateWindow(self.hwnd);
            }
        }
        true
    }

    /// Show only the rectangle (x, y, w, h) of the following frames (`present`), scaled to the window like a whole
    /// frame (the Fan edition's organiser: its 800×600 area). `None`: the whole frame. A rectangle that is not inside
    /// the frame, or is the frame itself, counts as `None`. Mouse positions ([`Window::to_frame`]) stay in the
    /// full frame's coordinates. Applies to the next `present` only (the view is then cleared, so a window that
    /// does not call this every frame always shows whole frames); the game windows never call it.
    pub fn set_view(&self, view: Option<(i32, i32, i32, i32)>) {
        VIEW.with(|v| v.set(view));
    }

    /// Change the logical frame on this window without destroying or hiding it (menu ↔ game transitions).
    pub fn set_frame_size(&self, w: u32, h: u32) {
        let size = (w.max(1) as i32, h.max(1) as i32);
        UNIT.with(|u| u.set(size));
        let fullscreen = SETTINGS.with(|s| s.get().fullscreen);
        if FULLSCREEN.with(|f| f.get().is_some()) != fullscreen {
            // SAFETY: this Window owns a live HWND on this thread.
            unsafe { set_fullscreen(self.hwnd, fullscreen) };
        }
        VIEW.with(|v| v.set(None));
        FRAME.with(|f| *f.borrow_mut() = Frame { bgra: Vec::new(), w: 0, h: 0, ox: 0, oy: 0, cropped: false, text: None });
        FRAME_GEN.with(|g| g.set(g.get().wrapping_add(1)));
        trace_window(&format!("set_frame_size {}x{}", size.0, size.1), self.hwnd);
        if self.is_open() {
            // SAFETY: live window handle; force a repaint of the still-visible client while the new scene draws.
            unsafe {
                InvalidateRect(self.hwnd, null(), 0);
                UpdateWindow(self.hwnd);
            }
        }
    }

    /// Record a named front-end transition when `OPENGOC_WINDOW_TRACE` is set.
    pub fn trace_transition(&self, name: &str) {
        trace_window(&format!("transition={name}"), self.hwnd);
    }

    /// Capture the last presented frame, including the view crop, scaling and letterbox.
    pub fn screenshot_png(&self) -> Option<Vec<u8>> {
        let mut rect = RECT::default();
        // SAFETY: live window and writable client rectangle.
        if !self.is_open() || unsafe { GetClientRect(self.hwnd, &mut rect) } == 0 {
            return None;
        }
        let (w, h) = (rect.right as usize, rect.bottom as usize);
        FRAME.with(|f| {
            let f = f.borrow();
            if w == 0 || h == 0 || f.bgra.is_empty() {
                return None;
            }
            let px = crate::display::shown_text(&f.bgra, f.w as usize, f.h as usize, w, h, &display_settings(), f.cropped, (f.ox, f.oy), f.text.as_ref());
            Some(crate::png::encode(&px, w, h))
        })
    }

    /// How many times larger than itself the window shows a whole `w`×`h` frame now ([`crate::display::enlargement`]).
    pub fn enlargement(&self, w: u32, h: u32) -> f64 {
        let mut client = RECT::default();
        // SAFETY: live window handle, writable RECT.
        if !self.is_open() || unsafe { GetClientRect(self.hwnd, &mut client) } == 0 {
            return 1.0;
        }
        crate::display::enlargement(client.right, client.bottom, w as i32, h as i32, display_settings().mode)
    }

    /// Client coordinates (of the mouse events) → frame coordinates (crate::display::to_frame).
    pub fn to_frame(&self, x: i32, y: i32) -> (i32, i32) {
        let mut client = RECT::default();
        if self.is_open() {
            // SAFETY: live window handle, writable RECT.
            unsafe { GetClientRect(self.hwnd, &mut client) };
        }
        let (fw, fh, ox, oy) = FRAME.with(|f| {
            let f = f.borrow();
            if f.w > 0 { (f.w as i32, f.h as i32, f.ox, f.oy) } else { let u = UNIT.with(|u| u.get()); (u.0, u.1, 0, 0) }
        });
        crate::display::view_to_frame(current_layout(client), fw, fh, ox, oy, x, y)
    }

    /// Frame coordinates → the first client pixel that shows them (the inverse of [`Window::to_frame`]): where a
    /// scripted press must land to reach a frame point (the game's `--drive` test aid).
    pub fn frame_to_client(&self, fx: i32, fy: i32) -> (i32, i32) {
        let mut client = RECT::default();
        if self.is_open() {
            // SAFETY: live window handle, writable RECT.
            unsafe { GetClientRect(self.hwnd, &mut client) };
        }
        let (fw, fh, ox, oy) = FRAME.with(|f| {
            let f = f.borrow();
            if f.w > 0 { (f.w as i32, f.h as i32, f.ox, f.oy) } else { let u = UNIT.with(|u| u.get()); (u.0, u.1, 0, 0) }
        });
        crate::display::frame_to_client(current_layout(client), fw, fh, fx - ox, fy - oy)
    }

    /// Events for the next [`Window::poll_events`] to return before the window's own (the game's `--drive` test aid:
    /// scripted presses and keys take the same path as the player's).
    pub fn inject(&self, events: impl IntoIterator<Item = Event>) {
        for e in events {
            push(e);
        }
    }

    /// The mouse position in frame coordinates while this window is the foreground window, else `None`
    /// (for polled input such as edge scrolling; the position may lie outside the frame).
    pub fn cursor_frame_pos(&self) -> Option<(i32, i32)> {
        if !self.is_open() {
            return None;
        }
        let mut p = POINT::default();
        // SAFETY: live window handle, writable POINT.
        let ok = unsafe { GetForegroundWindow() == self.hwnd && GetCursorPos(&mut p) != 0 && ScreenToClient(self.hwnd, &mut p) != 0 };
        ok.then(|| self.to_frame(p.x, p.y))
    }

    /// Report mouse-wheel turns as [`Event::Wheel`] (the map editor). Off by default: the game's windows do not
    /// call this and get no wheel events, as before.
    pub fn enable_wheel(&self) {
        WHEEL.with(|w| w.set(true));
    }

    /// Report the close box / Alt+F4 as [`Event::CloseRequested`] and keep the window open (the map editor asks
    /// about unsaved changes first). Off by default: the game's windows close at once, as before.
    pub fn ask_before_close(&self) {
        ASK_CLOSE.with(|a| a.set(true));
    }

    /// Keep the system arrow over the client area (tools, or when the game cannot draw its own pointer).
    pub fn set_system_cursor(&self, on: bool) {
        SYSTEM_CURSOR.with(|c| c.set(on));
    }

    /// Dispatch pending messages and return the events they produced. With `wait`, block until at
    /// least one message arrives first.
    pub fn poll_events(&self, wait: bool) -> Vec<Event> {
        // SAFETY: MSG is plain data; the message functions get valid pointers to it.
        unsafe {
            if wait && self.is_open() {
                WaitMessage();
            }
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let ev = EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()));
        if ev.contains(&Event::Closed) {
            self.alive.set(false);
        }
        ev
    }

    /// Destroy the window (a [`Event::Closed`] follows from the next [`Window::poll_events`]).
    pub fn close(&self) {
        if self.alive.get() {
            trace_window("DestroyWindow", self.hwnd);
            // SAFETY: live window handle owned by this thread.
            unsafe { DestroyWindow(self.hwnd) };
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.close();
        let _ = self.poll_events(false);
    }
}

/// The primary monitor's size in pixels and its DPI (96 = 100 %; `GetDpiForSystem`, 96 where Windows has none),
/// measured DPI aware (the process becomes DPI aware here, as before its first window). `None` if Windows cannot
/// tell (no monitor).
pub fn desktop_size() -> Option<(i32, i32, u32)> {
    dpi_aware();
    // SAFETY: plain Win32 calls; `mi` is a properly sized MONITORINFO; the procedure address, when found, is
    // `GetDpiForSystem() -> UINT`.
    unsafe {
        let mut mi = MONITORINFO { cb_size: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        // MONITOR_DEFAULTTOPRIMARY = 1
        if GetMonitorInfoW(MonitorFromPoint(POINT::default(), 1), &mut mi) == 0 {
            return None;
        }
        let r = mi.rc_monitor;
        let p = user32_proc(b"GetDpiForSystem\0");
        let dpi = if p.is_null() {
            96
        } else {
            let f: unsafe extern "system" fn() -> u32 = std::mem::transmute(p);
            f().max(1)
        };
        Some((r.right - r.left, r.bottom - r.top, dpi)).filter(|&(w, h, _)| w > 0 && h > 0)
    }
}

/// The display settings now (scale mode, sampling, fullscreen).
pub fn display_settings() -> crate::display::Settings {
    SETTINGS.with(|s| s.get())
}

/// Set the display settings for the windows created after this (fullscreen) and the shown ones (scale mode,
/// sampling: from their next repaint). Not stored.
pub fn set_display_settings(s: crate::display::Settings) {
    SETTINGS.with(|c| c.set(s));
}

/// The program's display settings: the ones stored under `HKEY_CURRENT_USER\<key>` (crate::display::Settings
/// value names), then the command-line options (`--display integer|fit|stretch`, `--smooth` / `--sharp`, `--display-filter`,
/// `--fullscreen` / `--windowed`). From now on the F11 keys store their changes there; the command-line options
/// alone are not stored. Returns the settings.
pub fn init_display(key: &'static str, args: &[String]) -> crate::display::Settings {
    let stored = crate::display::Settings::from_stored(|n| crate::registry::read_dword(key, n));
    let s = stored.with_args(args);
    SETTINGS.with(|c| c.set(s));
    STORE_KEY.with(|k| k.set(Some(key)));
    s
}

/// The wrapping millisecond uptime used by the original's game constructors.
pub fn tick_count() -> u32 {
    // SAFETY: GetTickCount has no arguments or pointer results.
    unsafe { GetTickCount() }
}

/// The local date and time: (year, month, day, hour, minute, second). Used to name a feedback report's folder.
pub fn local_time() -> (u32, u32, u32, u32, u32, u32) {
    // SYSTEMTIME is eight u16: year, month, day of week, day, hour, minute, second, milliseconds.
    let mut t = [0u16; 8];
    // SAFETY: GetLocalTime fills the writable 16-byte SYSTEMTIME it is given.
    unsafe { GetLocalTime(&mut t) };
    (u32::from(t[0]), u32::from(t[1]), u32::from(t[3]), u32::from(t[4]), u32::from(t[5]), u32::from(t[6]))
}

/// Sleep for `ms` milliseconds (frame pacing).
pub fn sleep_ms(ms: u32) {
    // SAFETY: no pointers involved.
    unsafe { Sleep(ms) };
}

#[cfg(test)]
mod reuse_tests {
    use super::{reuse_show_cmd, Event, Window};

    /// Exercise real WndProc event delivery without showing/activating a window or moving the mouse.
    #[test]
    fn hidden_window_focus_resize_and_wheel_events() {
        use super::*;
        let old = display_settings();
        set_display_settings(crate::display::Settings { fullscreen: false, ..old });
        let win = Window::create_with_visibility("OpenGOC hidden input test", 640, 480, 1, 1, false, false).unwrap();
        let hwnd = win.hwnd;
        win.enable_wheel();
        let _ = win.poll_events(false);
        unsafe {
            wnd_proc(hwnd, WM_ACTIVATEAPP, 0, 0);
            wnd_proc(hwnd, WM_ACTIVATEAPP, 0, 0); // unchanged focus is not repeated
            wnd_proc(hwnd, WM_ACTIVATEAPP, 1, 0);
            SetWindowPos(hwnd, null_mut(), 0, 0, 1000, 750, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        let events = win.poll_events(false);
        assert_eq!(events.iter().filter_map(|e| match e { Event::Focus(on) => Some(*on), _ => None }).collect::<Vec<_>>(), vec![false, true]);
        let mut client = RECT::default();
        assert_ne!(unsafe { GetClientRect(hwnd, &mut client) }, 0);
        assert!(events.contains(&Event::Resized(client.right as u32, client.bottom as u32)));
        let (x, y) = (client.right / 2, client.bottom / 2);
        // ScreenToClient(0,0) gives the negative screen origin of the client; invert it without GetCursorPos.
        let mut origin = POINT::default();
        assert_ne!(unsafe { ScreenToClient(hwnd, &mut origin) }, 0);
        let lp = ((x - origin.x) as u16 as usize | ((y - origin.y) as u16 as usize) << 16) as isize;
        unsafe { wnd_proc(hwnd, WM_MOUSEWHEEL, 120usize << 16, lp); }
        assert!(win.poll_events(false).contains(&Event::Wheel(x, y, 120)));
        assert_eq!(unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & WS_VISIBLE, 0, "test window stays hidden");
        drop(win);
        set_display_settings(old);
    }

    /// The sharp text goes over the scaled frame in the window's own size and into its screenshots; other words on the
    /// same pixels are a new picture, the same words are not, and a plain frame after it has none.
    #[test]
    fn sharp_text_is_presented_and_in_the_screenshot() {
        use crate::sharptext::{Face, Glyph, Log, Text};
        let win = Window::create_with_visibility("OpenGOC hidden text test", 320, 240, 2, 1, false, false).unwrap();
        let size = win.enlargement(320, 240);
        assert!(size > 1.0, "{size}");
        let px = vec![0xFFFFFFu32; 320 * 240];
        let words = |ink: u32| {
            let glyphs: Vec<Glyph> = b"Hamburg".iter().enumerate().map(|(i, &code)| Glyph { code, x: 20 + 7 * i as i32, w: 6, first: i == 0 }).collect();
            let mut log = Log::new(320, 240, size);
            assert!(log.add(Text { face: Face::Window, ink, base: 40, size: 9.0, clip: (0, 0, 320, 240), glyphs: &glyphs }));
            Some(log.overlay())
        };
        assert!(win.present_px(&px, 320, 240));
        let plain = win.screenshot_png().unwrap();
        assert!(win.present_text(&px, 320, 240, words(0)), "new words on the same pixels");
        let black = win.screenshot_png().unwrap();
        assert!(!win.present_text(&px, 320, 240, words(0)), "nothing changed");
        assert!(win.present_text(&px, 320, 240, words(0xFF0000)), "another colour");
        assert!(black != plain && win.screenshot_png().unwrap() != black);
        assert!(win.present_px(&px, 320, 240), "the words are gone");
        assert!(win.screenshot_png().unwrap() == plain);
    }

    #[test]
    fn window_class_is_reused_across_threads() {
        for _ in 0..3 {
            std::thread::spawn(|| {
                super::set_display_settings(crate::display::Settings { fullscreen: false, ..Default::default() });
                let win = Window::create_with_visibility("OpenGOC thread test", 640, 480, 1, 1, false, false).unwrap();
                assert!(win.is_open());
                drop(win);
            }).join().unwrap();
        }
    }

    #[test]
    fn kept_window_state() {
        assert_eq!(reuse_show_cmd(3), 3); // maximised stays maximised
        assert_eq!(reuse_show_cmd(1), 1);
        assert_eq!(reuse_show_cmd(2), 1); // minimised comes back normal
        assert_eq!(reuse_show_cmd(0), 1);
    }

    #[test]
    fn menu_game_menu_frame_switch_reuses_the_window_without_minimizing() {
        let old = super::display_settings();
        super::set_display_settings(crate::display::Settings { fullscreen: false, ..old });
        let win = Window::create_with_visibility("OpenGOC test", 640, 480, 1, 1, false, false).unwrap();
        let hwnd = win.hwnd;
        win.set_frame_size(1024, 768);
        assert_eq!(win.hwnd, hwnd, "menu → game keeps the same HWND");
        win.set_frame_size(640, 480);
        assert_eq!(win.hwnd, hwnd, "game → menu keeps the same HWND");
        assert_eq!(unsafe { super::IsIconic(hwnd) }, 0, "frame changes must not minimize the window");
        assert!(!win.poll_events(false).contains(&Event::Focus(false)), "frame changes must not trigger focus loss");
        drop(win);
        super::set_display_settings(old);
    }
}
