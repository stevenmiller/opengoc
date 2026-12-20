// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher window: one plain Win32 top-level window with standard controls (a list view with check
//! boxes, buttons, a profile choice list, text fields and per-mod settings controls).
//!
//! Why standard controls rather than the platform crate's frame-buffer window: this app is mostly text
//! entry and lists — profile names, executable paths, a checked list — where Windows' own controls bring
//! selection, keyboard navigation, IME, the clipboard, DPI-scaled fonts and accessibility for free, while
//! a hand-drawn frame would have to re-implement all of them. The mods crate's on-screen manager stays the
//! in-game one (Ctrl+M); this window draws nothing itself. Decision: docs/decisions/mods.md.
//!
//! The window is per-monitor DPI aware and resizable (a minimum size keeps the layout whole). The state
//! is the truth: [`App::sync`] copies it into the controls, and the command / notification handlers copy
//! the controls back into it. [`self_test`] builds the very same window off-screen and prints it into a
//! PNG, so the frame can be checked without a desktop.

#![allow(clippy::upper_case_acronyms)]

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use crate::launch::{self, LaunchMode, LaunchPlan, ModSupport};
use crate::settings::LauncherSettings;
use crate::state::{LauncherState, SettingKind};

type HWND = *mut c_void;
type HDC = *mut c_void;
type HINSTANCE = *mut c_void;
type HANDLE = *mut c_void;
type HGDIOBJ = *mut c_void;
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
struct NMHDR {
    hwnd_from: HWND,
    id_from: usize,
    code: u32,
}

#[repr(C)]
struct NMLVGETINFOTIPW {
    hdr: NMHDR,
    flags: u32,
    text: *mut u16,
    text_max: i32,
    item: i32,
    sub_item: i32,
    l_param: isize,
}

#[repr(C)]
struct MINMAXINFO {
    reserved: POINT,
    max_size: POINT,
    max_position: POINT,
    min_track: POINT,
    max_track: POINT,
}

#[repr(C)]
struct INITCOMMONCONTROLSEX {
    size: u32,
    icc: u32,
}

#[repr(C)]
struct LVITEMW {
    mask: u32,
    i_item: i32,
    i_sub_item: i32,
    state: u32,
    state_mask: u32,
    psz_text: *mut u16,
    cch_text_max: i32,
    i_image: i32,
    l_param: isize,
    i_indent: i32,
    i_group_id: i32,
    c_columns: u32,
    pu_columns: *mut u32,
    pi_col_fmt: *mut i32,
    i_group: i32,
}

#[repr(C)]
struct LVCOLUMNW {
    mask: u32,
    fmt: i32,
    cx: i32,
    psz_text: *mut u16,
    cch_text: i32,
    i_sub_item: i32,
    i_image: i32,
    i_order: i32,
    cx_min: i32,
    cx_default: i32,
    cx_ideal: i32,
}

#[repr(C)]
struct OFNW {
    l_struct_size: u32,
    hwnd_owner: HWND,
    h_instance: HINSTANCE,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: *mut c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[repr(C)]
struct BITMAPINFOHEADER {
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
struct BITMAPINFO {
    header: BITMAPINFOHEADER,
    colors: [u32; 1],
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    fn LoadIconW(inst: HINSTANCE, name: *const u16) -> HANDLE;
    #[allow(clippy::too_many_arguments)]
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
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(code: i32);
    fn SendMessageW(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    fn SetWindowTextW(hwnd: HWND, text: *const u16) -> i32;
    fn GetWindowTextW(hwnd: HWND, text: *mut u16, max: i32) -> i32;
    fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
    fn MoveWindow(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
    fn EnableWindow(hwnd: HWND, enable: i32) -> i32;
    fn LoadCursorW(inst: HINSTANCE, name: *const u16) -> HANDLE;
    fn AdjustWindowRectEx(rect: *mut RECT, style: u32, menu: i32, ex_style: u32) -> i32;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
    fn ClientToScreen(hwnd: HWND, p: *mut POINT) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn PrintWindow(hwnd: HWND, hdc: HDC, flags: u32) -> i32;
    fn GetFocus() -> HWND;
    fn GetWindowLongW(hwnd: HWND, index: i32) -> i32;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn SetTimer(hwnd: HWND, id: usize, interval: u32, callback: *const c_void) -> usize;
    fn KillTimer(hwnd: HWND, id: usize) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(hwnd: HWND, operation: *const u16, file: *const u16, parameters: *const u16,
        directory: *const u16, show: i32) -> HANDLE;
}

#[link(name = "gdi32")]
extern "system" {
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        h: i32,
        w: i32,
        esc: i32,
        orient: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        out_prec: u32,
        clip_prec: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> HGDIOBJ;
    fn DeleteObject(obj: HGDIOBJ) -> i32;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> i32;
    fn CreateCompatibleBitmap(hdc: HDC, w: i32, h: i32) -> HGDIOBJ;
    fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn GetDIBits(hdc: HDC, bmp: HGDIOBJ, start: u32, lines: u32, bits: *mut c_void, info: *mut BITMAPINFO, usage: u32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn GetProcAddress(module: HINSTANCE, name: *const u8) -> *mut c_void;
}

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(icc: *const INITCOMMONCONTROLSEX) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OFNW) -> i32;
    fn GetSaveFileNameW(ofn: *mut OFNW) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    fn CoUninitialize();
}

// Window messages and styles.
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
const ES_AUTOHSCROLL: u32 = 0x0080;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const CBS_DROPDOWN: u32 = 0x0002;
const CBS_HASSTRINGS: u32 = 0x0200;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const SS_LEFT: u32 = 0x0000;
const LVS_REPORT: u32 = 0x0001;
const LVS_SINGLESEL: u32 = 0x0004;
const LVS_SHOWSELALWAYS: u32 = 0x0008;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_TIMER: u32 = 0x0113;
const WM_CLOSE: u32 = 0x0010;
const WM_SETFONT: u32 = 0x0030;
const WM_COMMAND: u32 = 0x0111;
const WM_NOTIFY: u32 = 0x004E;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_KEYDOWN: u32 = 0x0100;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_PRINT: u32 = 0x0317;
const PRF_CLIENT: usize = 0x4;
const PRF_ERASEBKGND: usize = 0x8;
const PRF_CHILDREN: usize = 0x10;
const CBN_SELCHANGE: u32 = 1;
const CBN_EDITCHANGE: u32 = 5;
const CBN_KILLFOCUS: u32 = 4;
const EN_CHANGE: u32 = 0x0300;
const EN_KILLFOCUS: u32 = 0x0200;
const ES_NUMBER: u32 = 0x2000;
const BM_SETCHECK: u32 = 0x00F1;
const BM_GETCHECK: u32 = 0x00F0;
const BST_CHECKED: usize = 1;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_GETLBTEXT: u32 = 0x0148;
const CB_GETLBTEXTLEN: u32 = 0x0149;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const LVM_FIRST: u32 = 0x1000;
const LVM_DELETEALLITEMS: u32 = LVM_FIRST + 9;
const LVM_GETNEXTITEM: u32 = LVM_FIRST + 12;
const LVM_SETCOLUMNWIDTH: u32 = LVM_FIRST + 30;
const LVM_GETITEMSTATE: u32 = LVM_FIRST + 44;
const LVM_SETITEMSTATE: u32 = LVM_FIRST + 43;
const LVM_INSERTITEMW: u32 = LVM_FIRST + 77;
const LVM_SETITEMTEXTW: u32 = LVM_FIRST + 116;
const LVM_INSERTCOLUMNW: u32 = LVM_FIRST + 97;
const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = LVM_FIRST + 54;
const LVIF_TEXT: u32 = 0x0001;
const LVIF_STATE: u32 = 0x0008;
const LVIS_FOCUSED: u32 = 0x0001;
const LVIS_SELECTED: u32 = 0x0002;
const LVIS_STATEIMAGEMASK: u32 = 0xF000;
const LVCF_FMT: u32 = 0x0001;
const LVCF_WIDTH: u32 = 0x0002;
const LVCF_TEXT: u32 = 0x0004;
const LVCF_SUBITEM: u32 = 0x0008;
const LVNI_SELECTED: usize = 0x0002;
const LVS_EX_FULLROWSELECT: u32 = 0x0000_0020;
const LVS_EX_CHECKBOXES: u32 = 0x0000_0004;
const LVS_EX_INFOTIP: u32 = 0x0000_0400;
const LVS_EX_DOUBLEBUFFER: u32 = 0x0001_0000;
const LVN_GETINFOTIPW: u32 = (-158i32) as u32;
const ICC_LISTVIEW_CLASSES: u32 = 0x0000_0001;
const SW_SHOW: i32 = 5;
const SW_SHOWNOACTIVATE: i32 = 4;
const SW_HIDE: i32 = 0;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const VK_ESCAPE: usize = 0x1B;
const VK_SPACE: usize = 0x20;
const VK_RETURN: usize = 0x0D;
const CW_USEDEFAULT: i32 = 0x8000_0000_u32 as i32;
const IDC_ARROW: usize = 32512;
const OFN_READONLY: u32 = 0x0001;
const OFN_OVERWRITEPROMPT: u32 = 0x0002;
const OFN_HIDEREADONLY: u32 = 0x0004;
const OFN_PATHMUSTEXIST: u32 = 0x0800;
const OFN_FILEMUSTEXIST: u32 = 0x1000;
const OFN_NOCHANGEDIR: u32 = 0x0008;
const BM_SETSTYLE: u32 = 0x00F4;
const BS_PUSHBUTTON: usize = 0;
const BS_DEFPUSHBUTTON: usize = 1;
const BS_TYPEMASK: u32 = 0x000F;
const GWL_STYLE: i32 = -16;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const CLASS_NAME: &str = "OpenGOCLauncherWindow";
const TITLE: &str = "OpenGOC Launcher";

// Control identifiers (the profile / mod pane).
const ID_PROFILE_COMBO: i32 = 100;
const ID_PROFILE_NAME: i32 = 101;
const ID_PROFILE_NEW: i32 = 102;
const ID_PROFILE_RENAME: i32 = 103;
const ID_PROFILE_DELETE: i32 = 104;
const ID_PROFILE_RESET: i32 = 105;
const ID_PROFILE_EXPORT: i32 = 106;
const ID_PROFILE_IMPORT: i32 = 107;
const ID_LIST: i32 = 110;
const ID_UP: i32 = 111;
const ID_DOWN: i32 = 112;
const ID_GAME_EXE: i32 = 120;
const ID_BROWSE_DIR: i32 = 121;
const ID_GAME_PROG: i32 = 122;
const ID_VIEW_LABEL: i32 = 123;
const ID_VIEW_COMBO: i32 = 124;
const ID_UI_SCALE_COMBO: i32 = 125;
const ID_BROWSE_PROG: i32 = 123;
const ID_PLAY: i32 = 130;
const ID_PLAY_VANILLA: i32 = 131;
const ID_CLOSE_AFTER: i32 = 132;
const ID_ORIGINAL_BUGS: i32 = 133;
const ID_CHECK_UPDATES: i32 = 134;
const ID_UPDATE_BUTTON: i32 = 135;
const ID_UPDATE_LINE: i32 = 136;
const UPDATE_TIMER: usize = 1;
const ID_STATUS: i32 = 140;
const ID_HINT: i32 = 141;
const ID_SETTINGS_LABEL: i32 = 142;
const ID_PROFILE_LABEL: i32 = 143;
const ID_DIR_LABEL: i32 = 144;
const ID_PROG_LABEL: i32 = 145;
/// One settings row uses four ids: label, choice list, number field, check box.
const ID_SETTING_BASE: i32 = 200;

fn setting_row_of(id: i32) -> Option<(usize, i32)> {
    let n = (id - ID_SETTING_BASE).max(-1);
    if !(0..crate::layout::SETTING_ROWS as i32 * 4).contains(&n) {
        return None;
    }
    Some(((n / 4) as usize, n % 4))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Set while the controls are being filled from the state: their own notifications are ignored then
    /// (a list view reports every programmatic check-state change back to its parent).
    static UPDATING: Cell<bool> = const { Cell::new(false) };
    static CLASS_REGISTERED: Cell<bool> = const { Cell::new(false) };
    /// The view-size combo's choices are added once (they are the launcher's own list, not a profile's).
    static VIEW_COMBO_FILLED: Cell<bool> = const { Cell::new(false) };
    /// The font is owned by the process for the window's life (controls only borrow it).
    static FONT: Cell<HGDIOBJ> = const { Cell::new(null_mut()) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    // A message can arrive while the state is being updated (resizing a control sends notifications, and
    // the window may be resized from inside `with_app`): skip it rather than panic; the caller syncs next.
    APP.with(|a| match a.try_borrow_mut() {
        Ok(mut app) => app.as_mut().map(f),
        Err(_) => None,
    })
}

/// Physical pixels for a logical size at `dpi`.
fn scaled(n: i32, dpi: u32) -> i32 {
    ((i64::from(n) * i64::from(dpi.max(48)) + 48) / 96) as i32
}

/// Per-monitor DPI awareness (V2 where available), once per process before the first window.
fn dpi_aware() {
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| {
        // SAFETY: NUL-terminated name; the address, when found, is
        // `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT) -> BOOL` (-4 = PER_MONITOR_AWARE_V2).
        unsafe {
            let user32 = wide("user32.dll");
            let module = GetModuleHandleW(user32.as_ptr());
            let p = if module.is_null() { null_mut() } else { GetProcAddress(module, c"SetProcessDpiAwarenessContext".as_ptr() as *const u8) };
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

/// The monitor's DPI for the process (96 where Windows has no `GetDpiForSystem`).
fn system_dpi() -> u32 {
    dpi_aware();
    // SAFETY: the address, when found, is `GetDpiForSystem() -> UINT`.
    unsafe {
        let user32 = wide("user32.dll");
        let module = GetModuleHandleW(user32.as_ptr());
        let p = if module.is_null() { null_mut() } else { GetProcAddress(module, c"GetDpiForSystem".as_ptr() as *const u8) };
        if p.is_null() {
            return 96;
        }
        let f: unsafe extern "system" fn() -> u32 = std::mem::transmute(p);
        match f() {
            0 => 96,
            d => d,
        }
    }
}

/// The window's DPI (96 where Windows has no `GetDpiForWindow`).
fn window_dpi(hwnd: HWND) -> u32 {
    // SAFETY: the address, when found, is `GetDpiForWindow(HWND) -> UINT`.
    unsafe {
        let user32 = wide("user32.dll");
        let module = GetModuleHandleW(user32.as_ptr());
        let p = if module.is_null() { null_mut() } else { GetProcAddress(module, c"GetDpiForWindow".as_ptr() as *const u8) };
        if p.is_null() {
            return 96;
        }
        let f: unsafe extern "system" fn(HWND) -> u32 = std::mem::transmute(p);
        match f(hwnd) {
            0 => 96,
            d => d,
        }
    }
}

unsafe fn set_text(h: HWND, s: &str) {
    let t = wide(s);
    SetWindowTextW(h, t.as_ptr());
}

unsafe fn get_text(h: HWND) -> String {
    let n = GetWindowTextLengthW(h);
    if n <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; n as usize + 1];
    let got = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..got.max(0) as usize])
}

unsafe fn enable(h: HWND, on: bool) {
    EnableWindow(h, i32::from(on));
}

#[allow(clippy::too_many_arguments)]
unsafe fn control(parent: HWND, class: &str, text: &str, style: u32, ex: u32, id: i32) -> HWND {
    let class = wide(class);
    let text = wide(text);
    let hwnd = CreateWindowExW(
        ex,
        class.as_ptr(),
        text.as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        0,
        0,
        0,
        0,
        parent,
        id as isize as *mut c_void,
        GetModuleHandleW(null()),
        null_mut(),
    );
    let font = FONT.with(|f| f.get());
    if !font.is_null() {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
    }
    hwnd
}

unsafe fn combo_add(h: HWND, s: &str) {
    let t = wide(s);
    SendMessageW(h, CB_ADDSTRING, 0, t.as_ptr() as isize);
}

unsafe fn combo_item(h: HWND, i: usize) -> String {
    let len = SendMessageW(h, CB_GETLBTEXTLEN, i, 0);
    if len < 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    let got = SendMessageW(h, CB_GETLBTEXT, i, buf.as_mut_ptr() as isize);
    String::from_utf16_lossy(&buf[..got.max(0) as usize])
}

unsafe fn list_checked(h: HWND, i: i32) -> bool {
    let state = SendMessageW(h, LVM_GETITEMSTATE, i as usize, LVIS_STATEIMAGEMASK as isize) as u32;
    (state >> 12) & 0xF == 2
}

unsafe fn list_select(h: HWND, i: i32) {
    let mut item: LVITEMW = std::mem::zeroed();
    item.mask = LVIF_STATE;
    item.i_item = i;
    item.state_mask = LVIS_SELECTED | LVIS_FOCUSED;
    item.state = LVIS_SELECTED | LVIS_FOCUSED;
    SendMessageW(h, LVM_SETITEMSTATE, i as usize, &mut item as *mut LVITEMW as isize);
}

unsafe fn list_add(h: HWND, i: i32, label: &str, description: &str, checked: bool) {
    let mut text = wide(label);
    let mut item: LVITEMW = std::mem::zeroed();
    item.mask = LVIF_TEXT;
    item.i_item = i;
    item.i_sub_item = 0;
    item.psz_text = text.as_mut_ptr();
    item.cch_text_max = text.len() as i32;
    SendMessageW(h, LVM_INSERTITEMW, 0, &mut item as *mut LVITEMW as isize);
    // The check box's state image is set after the item exists: the common control ignores it on insert.
    let mut state: LVITEMW = std::mem::zeroed();
    state.mask = LVIF_STATE;
    state.i_item = i;
    state.state_mask = LVIS_STATEIMAGEMASK;
    state.state = (if checked { 2 } else { 1 }) << 12;
    SendMessageW(h, LVM_SETITEMSTATE, i as usize, &mut state as *mut LVITEMW as isize);
    let mut desc = wide(description);
    let mut sub: LVITEMW = std::mem::zeroed();
    sub.mask = LVIF_TEXT;
    sub.i_item = i;
    sub.i_sub_item = 1;
    sub.psz_text = desc.as_mut_ptr();
    sub.cch_text_max = desc.len() as i32;
    SendMessageW(h, LVM_SETITEMTEXTW, i as usize, &mut sub as *mut LVITEMW as isize);
}

fn write_infottip(description: &str, dst: &mut [u16]) {
    if dst.is_empty() {
        return;
    }
    let mut count = 0;
    for ch in description.chars() {
        let mut encoded = [0u16; 2];
        let units = ch.encode_utf16(&mut encoded);
        if count + units.len() >= dst.len() {
            break;
        }
        dst[count..count + units.len()].copy_from_slice(units);
        count += units.len();
    }
    dst[count] = 0;
}

unsafe fn list_column(h: HWND, index: i32, title: &str, width: i32) {
    let mut text = wide(title);
    let mut col: LVCOLUMNW = std::mem::zeroed();
    col.mask = LVCF_FMT | LVCF_WIDTH | LVCF_TEXT | LVCF_SUBITEM;
    col.fmt = 0; // LVCFMT_LEFT
    col.cx = width;
    col.psz_text = text.as_mut_ptr();
    col.cch_text = text.len() as i32;
    col.i_sub_item = index;
    SendMessageW(h, LVM_INSERTCOLUMNW, index as usize, &mut col as *mut LVCOLUMNW as isize);
}

/// One settings row's controls; the choice list and number field occupy the same layout slot.
struct SettingControls {
    label: HWND,
    choice: HWND,
    number: HWND,
    check: HWND,
}

struct Controls {
    profile_label: HWND,
    profile_combo: HWND,
    profile_name: HWND,
    profile_new: HWND,
    profile_rename: HWND,
    profile_delete: HWND,
    profile_reset: HWND,
    profile_export: HWND,
    profile_import: HWND,
    list: HWND,
    up: HWND,
    down: HWND,
    settings_label: HWND,
    settings: Vec<SettingControls>,
    hint: HWND,
    view_label: HWND,
    view_combo: HWND,
    ui_scale_combo: HWND,
    dir_label: HWND,
    dir_edit: HWND,
    dir_browse: HWND,
    prog_label: HWND,
    prog_edit: HWND,
    prog_browse: HWND,
    status: HWND,
    close_after: HWND,
    original_bugs: HWND,
    check_updates: HWND,
    update_line: HWND,
    update_button: HWND,
    play_vanilla: HWND,
    play: HWND,
}

/// The window and its state.
struct App {
    hwnd: HWND,
    state: LauncherState,
    c: Controls,
    dpi: u32,
    /// Selects the compact vanilla-only launcher surface.
    mods_mode: bool,
    /// The profile the Delete button would remove on its second press.
    pending_delete: Option<String>,
    update_receiver: Option<std::sync::mpsc::Receiver<Option<String>>>,
}

impl App {
    fn new(state: LauncherState, mods_mode: bool) -> App {
        App {
            hwnd: null_mut(),
            state,
            c: Controls {
                profile_label: null_mut(),
                profile_combo: null_mut(),
                profile_name: null_mut(),
                profile_new: null_mut(),
                profile_rename: null_mut(),
                profile_delete: null_mut(),
                profile_reset: null_mut(),
                profile_export: null_mut(),
                profile_import: null_mut(),
                list: null_mut(),
                up: null_mut(),
                down: null_mut(),
                settings_label: null_mut(),
                settings: (0..crate::layout::SETTING_ROWS)
                    .map(|_| SettingControls { label: null_mut(), choice: null_mut(), number: null_mut(), check: null_mut() })
                    .collect(),
                hint: null_mut(),
                view_label: null_mut(),
                view_combo: null_mut(),
                ui_scale_combo: null_mut(),
                dir_label: null_mut(),
                dir_edit: null_mut(),
                dir_browse: null_mut(),
                prog_label: null_mut(),
                prog_edit: null_mut(),
                prog_browse: null_mut(),
                status: null_mut(),
                close_after: null_mut(),
                original_bugs: null_mut(),
                check_updates: null_mut(),
                update_line: null_mut(),
                update_button: null_mut(),
                play_vanilla: null_mut(),
                play: null_mut(),
            },
            dpi: 96,
            mods_mode,
            pending_delete: None,
            update_receiver: None,
        }
    }

    fn start_update_check(&mut self, fake: Option<String>) {
        if !self.state.check_updates { return; }
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_receiver = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(crate::update::check(true, fake.as_deref())); });
        unsafe { SetTimer(self.hwnd, UPDATE_TIMER, 200, null()); }
    }

    fn show_update(&self, version: &str) {
        unsafe {
            set_text(self.c.update_line, &format!("OpenGOC {version} is available"));
            ShowWindow(self.c.update_line, SW_SHOW);
            ShowWindow(self.c.update_button, SW_SHOW);
        }
    }

    fn poll_update(&mut self) {
        let result = self.update_receiver.as_ref().map(|rx| rx.try_recv());
        match result {
            Some(Ok(version)) => {
                unsafe { KillTimer(self.hwnd, UPDATE_TIMER); }
                self.update_receiver = None;
                if self.state.check_updates {
                    if let Some(version) = version { self.show_update(&version); }
                }
            }
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                unsafe { KillTimer(self.hwnd, UPDATE_TIMER); }
                self.update_receiver = None;
            }
            _ => {}
        }
    }

    /// Creates the controls (the window itself exists by now).
    fn create_controls(&mut self) {
        let hwnd = self.hwnd;
        let (cbs, es) = (CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_VSCROLL | WS_TABSTOP, ES_AUTOHSCROLL | WS_TABSTOP);
        // SAFETY: all calls take the live parent handle and valid strings.
        unsafe {
            let c = &mut self.c;
            c.profile_label = control(hwnd, "STATIC", "Profile:", SS_LEFT, 0, ID_PROFILE_LABEL);
            c.profile_combo = control(hwnd, "COMBOBOX", "", cbs, 0, ID_PROFILE_COMBO);
            c.profile_name = control(hwnd, "EDIT", "", es, WS_EX_CLIENTEDGE, ID_PROFILE_NAME);
            c.profile_new = control(hwnd, "BUTTON", "New", WS_TABSTOP, 0, ID_PROFILE_NEW);
            c.profile_rename = control(hwnd, "BUTTON", "Rename", WS_TABSTOP, 0, ID_PROFILE_RENAME);
            c.profile_delete = control(hwnd, "BUTTON", "Delete", WS_TABSTOP, 0, ID_PROFILE_DELETE);
            c.profile_reset = control(hwnd, "BUTTON", "Vanilla", WS_TABSTOP, 0, ID_PROFILE_RESET);
            c.profile_export = control(hwnd, "BUTTON", "Export", WS_TABSTOP, 0, ID_PROFILE_EXPORT);
            c.profile_import = control(hwnd, "BUTTON", "Import", WS_TABSTOP, 0, ID_PROFILE_IMPORT);

            let cc = INITCOMMONCONTROLSEX { size: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, icc: ICC_LISTVIEW_CLASSES };
            InitCommonControlsEx(&cc);
            c.list = control(hwnd, "SysListView32", "", LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | WS_VSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, ID_LIST);
            let ex = LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_INFOTIP | LVS_EX_DOUBLEBUFFER;
            SendMessageW(c.list, LVM_SETEXTENDEDLISTVIEWSTYLE, ex as usize, ex as isize);
            list_column(c.list, 0, "Mod", 220);
            list_column(c.list, 1, "Description", 380);
            c.up = control(hwnd, "BUTTON", "Move up", WS_TABSTOP, 0, ID_UP);
            c.down = control(hwnd, "BUTTON", "Move down", WS_TABSTOP, 0, ID_DOWN);

            c.settings_label = control(hwnd, "STATIC", "Settings of the selected mod:", SS_LEFT, 0, ID_SETTINGS_LABEL);
            for (i, row) in c.settings.iter_mut().enumerate() {
                let base = ID_SETTING_BASE + i as i32 * 4;
                row.label = control(hwnd, "STATIC", "", SS_LEFT, 0, base);
                row.choice = control(hwnd, "COMBOBOX", "", cbs, 0, base + 1);
                row.number = control(hwnd, "EDIT", "", es | ES_NUMBER, WS_EX_CLIENTEDGE, base + 2);
                row.check = control(hwnd, "BUTTON", "", BS_AUTOCHECKBOX | WS_TABSTOP, 0, base + 3);
            }
            c.hint = control(
                hwnd,
                "STATIC",
                "Tick the mods to enable. Order matters only for mods that draw over each other: a mod lower in the list draws on top.\nEnter / Space toggles the selected mod; Move up / Move down change the order.",
                SS_LEFT,
                0,
                ID_HINT,
            );
            c.view_label = control(hwnd, "STATIC", "View size:", SS_LEFT, 0, ID_VIEW_LABEL);
            // `CBS_DROPDOWN`: the list of the offered sizes plus a typed custom one, validated on the way out
            c.view_combo = control(hwnd, "COMBOBOX", "", CBS_DROPDOWN | CBS_HASSTRINGS | WS_VSCROLL | WS_TABSTOP, 0, ID_VIEW_COMBO);
            c.ui_scale_combo = control(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_VSCROLL | WS_TABSTOP, 0, ID_UI_SCALE_COMBO);
            c.dir_label = control(hwnd, "STATIC", "Your game (original):", SS_LEFT, 0, ID_DIR_LABEL);
            c.dir_edit = control(hwnd, "EDIT", "", es, WS_EX_CLIENTEDGE, ID_GAME_EXE);
            c.dir_browse = control(hwnd, "BUTTON", "Browse...", WS_TABSTOP, 0, ID_BROWSE_DIR);
            c.prog_label = control(hwnd, "STATIC", "OpenGOC game.exe:", SS_LEFT, 0, ID_PROG_LABEL);
            c.prog_edit = control(hwnd, "EDIT", "", es, WS_EX_CLIENTEDGE, ID_GAME_PROG);
            c.prog_browse = control(hwnd, "BUTTON", "Browse...", WS_TABSTOP, 0, ID_BROWSE_PROG);
            c.status = control(hwnd, "STATIC", "", SS_LEFT, 0, ID_STATUS);
            c.close_after = control(hwnd, "BUTTON", "Close launcher after starting", BS_AUTOCHECKBOX | WS_TABSTOP, 0, ID_CLOSE_AFTER);
            c.original_bugs = control(hwnd, "BUTTON", "Use original behavior", BS_AUTOCHECKBOX | WS_TABSTOP, 0, ID_ORIGINAL_BUGS);
            c.check_updates = control(hwnd, "BUTTON", "Check for updates at start", BS_AUTOCHECKBOX | WS_TABSTOP, 0, ID_CHECK_UPDATES);
            c.update_line = control(hwnd, "STATIC", "", SS_LEFT, 0, ID_UPDATE_LINE);
            c.update_button = control(hwnd, "BUTTON", "Release page", WS_TABSTOP, 0, ID_UPDATE_BUTTON);
            ShowWindow(c.update_line, SW_HIDE);
            ShowWindow(c.update_button, SW_HIDE);
            c.play_vanilla = control(hwnd, "BUTTON", "Play vanilla (no mods)", WS_TABSTOP, 0, ID_PLAY_VANILLA);
            c.play = control(hwnd, "BUTTON", if self.mods_mode { "Play (with these mods)" } else { "Play" }, WS_TABSTOP, 0, ID_PLAY);
            if !self.mods_mode {
                for h in [c.profile_label, c.profile_combo, c.profile_name, c.profile_new, c.profile_rename,
                    c.profile_delete, c.profile_reset, c.profile_export, c.profile_import, c.list, c.up, c.down,
                    c.hint, c.prog_label, c.prog_edit, c.prog_browse, c.play_vanilla]
                    .into_iter().chain(c.settings.iter().flat_map(|r| [r.label, r.choice, r.number, r.check])) {
                    ShowWindow(h, SW_HIDE);
                }
                set_text(c.dir_label, "Your game (original):");
                set_text(c.settings_label, "UI scale:");
            }
        }
        self.relayout();
        if self.state.safe_mode.is_some() {
            // In addition to the default-button style, put keyboard focus on vanilla for the first Enter.
            unsafe { SetFocus(self.c.play_vanilla) };
        }
    }

    /// Grows a window whose client is smaller than the minimum for its DPI (the first window is created
    /// for the system DPI, which on a mixed-DPI desktop can differ from the monitor it lands on).
    fn fit_minimum(&mut self) {
        let mut rc = RECT::default();
        // SAFETY: live window handle, writable RECTs.
        unsafe {
            GetClientRect(self.hwnd, &mut rc);
            let (min_w, min_h) = if self.mods_mode { (crate::layout::MIN_W, crate::layout::MIN_H) } else { (520, 280) };
            let (mw, mh) = (scaled(min_w, self.dpi), scaled(min_h, self.dpi));
            if rc.right >= mw && rc.bottom >= mh {
                return;
            }
            let mut wr = RECT::default();
            GetWindowRect(self.hwnd, &mut wr);
            let (fw, fh) = ((wr.right - wr.left) - rc.right, (wr.bottom - wr.top) - rc.bottom);
            SetWindowPos(
                self.hwnd,
                null_mut(),
                wr.left,
                wr.top,
                mw.max(rc.right) + fw,
                mh.max(rc.bottom) + fh,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        self.relayout();
    }

    fn relayout(&mut self) {
        let mut rc = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut rc) };
        if !self.mods_mode {
            let s = |n: i32| scaled(n, self.dpi);
            unsafe {
                let (w, h) = (rc.right, rc.bottom);
                MoveWindow(self.c.dir_label, s(10), s(14), s(150), s(24), 1);
                MoveWindow(self.c.dir_edit, s(165), s(14), (w - s(275)).max(s(160)), s(24), 1);
                MoveWindow(self.c.dir_browse, w - s(100), s(12), s(90), s(30), 1);
                MoveWindow(self.c.view_label, s(10), s(52), s(92), s(24), 1);
                MoveWindow(self.c.view_combo, s(105), s(52), s(170), s(184), 1);
                MoveWindow(self.c.settings_label, s(282), s(52), s(72), s(24), 1);
                MoveWindow(self.c.ui_scale_combo, s(356), s(52), s(70), s(104), 1);
                MoveWindow(self.c.original_bugs, s(10), s(90), s(220), s(24), 1);
                MoveWindow(self.c.close_after, s(240), s(90), s(260), s(24), 1);
                MoveWindow(self.c.check_updates, s(10), s(120), s(230), s(24), 1);
                MoveWindow(self.c.update_line, s(10), s(150), s(270), s(24), 1);
                MoveWindow(self.c.update_button, s(285), s(150), s(120), s(24), 1);
                MoveWindow(self.c.status, s(10), s(185), w - s(20), s(36), 1);
                MoveWindow(self.c.play, w - s(130), h - s(42), s(120), s(30), 1);
            }
            return;
        }
        let l = crate::layout::layout(rc.right, rc.bottom, self.dpi);
        let dpi = self.dpi;
        let s = |n: i32| scaled(n, dpi);
        // SAFETY: every handle is a live child of this window; MoveWindow only sets geometry.
        unsafe {
            let c = &self.c;
            let place = |h: HWND, r: crate::layout::Rect| {
                MoveWindow(h, r.x, r.y, r.w, r.h, 1);
            };
            place(c.profile_label, l.profile_label);
            // A combo box's window height is its drop-down extent (the closed part is one row).
            let drop = s(160);
            MoveWindow(c.profile_combo, l.profile_combo.x, l.profile_combo.y, l.profile_combo.w, l.profile_combo.h + drop, 1);
            place(c.profile_name, l.profile_name);
            place(c.profile_new, l.profile_new);
            place(c.profile_rename, l.profile_rename);
            place(c.profile_delete, l.profile_delete);
            place(c.profile_reset, l.profile_reset);
            place(c.profile_export, l.profile_export);
            place(c.profile_import, l.profile_import);
            place(c.list, l.list);
            SendMessageW(c.list, LVM_SETCOLUMNWIDTH, 0, s(230) as isize);
            let second = (l.list.w - s(230) - s(24)).max(s(120));
            SendMessageW(c.list, LVM_SETCOLUMNWIDTH, 1, second as isize);
            place(c.up, l.up);
            place(c.down, l.down);
            place(c.settings_label, l.settings_label);
            for (i, band) in l.setting_rows.iter().enumerate() {
                let (label, choice, check) = crate::layout::setting_parts(*band, dpi);
                if let Some(row) = c.settings.get(i) {
                    place(row.label, label);
                    MoveWindow(row.choice, choice.x, choice.y, choice.w, choice.h + drop, 1);
                    place(row.number, choice);
                    place(row.check, check);
                }
            }
            place(c.hint, l.hint);
            place(c.view_label, l.view_label);
            MoveWindow(c.view_combo, l.view_combo.x, l.view_combo.y, l.view_combo.w, l.view_combo.h + drop, 1);
            MoveWindow(c.ui_scale_combo, l.ui_scale_combo.x, l.ui_scale_combo.y, l.ui_scale_combo.w, l.ui_scale_combo.h + drop, 1);
            place(c.dir_label, l.dir_label);
            place(c.dir_edit, l.dir_edit);
            place(c.dir_browse, l.dir_browse);
            place(c.prog_label, l.prog_label);
            place(c.prog_edit, l.prog_edit);
            place(c.prog_browse, l.prog_browse);
            place(c.status, l.status);
            place(c.check_updates, l.check_updates);
            place(c.update_line, l.update_line);
            place(c.update_button, l.update_button);
            place(c.close_after, l.close_after);
            if self.mods_mode { place(c.original_bugs, l.original_bugs); }
            place(c.play_vanilla, l.play_vanilla);
            place(c.play, l.play);
        }
    }

    fn read_profile_name(&self) -> String {
        // SAFETY: live edit control.
        unsafe { get_text(self.c.profile_name).trim().to_string() }
    }

    fn status_text(&self) -> String {
        if crate::settings::ui_scale_needs_fallback(&self.state.view_size, &self.state.ui_scale) {
            if self.state.message.is_empty() {
                crate::settings::UI_SCALE_FALLBACK_NOTE.to_string()
            } else {
                format!("{} | {}", crate::settings::UI_SCALE_FALLBACK_NOTE, self.state.message)
            }
        } else if self.state.message.is_empty() {
            self.state.support.message()
        } else {
            format!("{} | {}", self.state.support.message(), self.state.message)
        }
    }

    fn refresh_status(&self) {
        // SAFETY: the status label is a live child control.
        unsafe { set_text(self.c.status, &self.status_text()) };
    }

    fn read_fields(&mut self) {
        // SAFETY: live edit controls.
        unsafe {
            self.state.game_exe = get_text(self.c.dir_edit);
            if self.mods_mode { self.state.game_program = get_text(self.c.prog_edit); }
            self.state.close_after_start = SendMessageW(self.c.close_after, BM_GETCHECK, 0, 0) as usize == BST_CHECKED;
            self.state.original_bugs = SendMessageW(self.c.original_bugs, BM_GETCHECK, 0, 0) as usize == BST_CHECKED;
        }
    }

    /// Copies the state into the controls. The list is rebuilt (a few rows), which also clears any
    /// selection the state no longer has.
    fn sync(&mut self) {
        UPDATING.with(|u| u.set(true));
        let rows = self.state.rows();
        let cursor = self.state.cursor();
        // SAFETY: every handle is a live control; the texts outlive the calls.
        unsafe {
            let c = &self.c;
            let message = self.state.message.clone();
            let support = self.state.support.clone();
            SendMessageW(c.profile_combo, CB_RESETCONTENT, 0, 0);
            for p in &self.state.profiles {
                combo_add(c.profile_combo, p);
            }
            if let Some(i) = self.state.profiles.iter().position(|p| p == self.state.profile_name()) {
                SendMessageW(c.profile_combo, CB_SETCURSEL, i, 0);
            }
            if get_text(c.profile_name) != self.state.profile_name() {
                set_text(c.profile_name, self.state.profile_name());
            }
            // the view-size choices, then the current one (a known size by its row, a custom one as text)
            if VIEW_COMBO_FILLED.with(|f| !f.replace(true)) {
                for (label, _) in crate::settings::VIEW_SIZES.iter() {
                    combo_add(c.view_combo, label);
                }
            }
            // A factor that would leave less than the 800x600 logical layout is unavailable at this view size.
            let ui_scale_blocked = crate::settings::ui_scale_needs_fallback(&self.state.view_size, "2");
            SendMessageW(c.ui_scale_combo, CB_RESETCONTENT, 0, 0);
            for (label, value) in crate::settings::UI_SCALES.iter() {
                if !ui_scale_blocked || *value != "2" {
                    combo_add(c.ui_scale_combo, label);
                }
            }
            // a stored 2x that does not fit: the game uses Auto (BUGS.md GU32), so the combo shows it
            let ui_scale = if ui_scale_blocked && self.state.ui_scale.trim() == "2" { "Auto" } else { crate::settings::ui_scale_label(&self.state.ui_scale) };
            if let Some(i) = crate::settings::UI_SCALES.iter().position(|(label, _)| *label == ui_scale) {
                SendMessageW(c.ui_scale_combo, CB_SETCURSEL, i, 0);
            }
            let shown = crate::settings::view_size_label(&self.state.view_size);
            let pick = crate::settings::VIEW_SIZES.iter().position(|(label, _)| *label == shown);
            match pick {
                Some(i) => {
                    SendMessageW(c.view_combo, CB_SETCURSEL, i, 0);
                }
                None => set_text(c.view_combo, shown),
            }
            if get_text(c.dir_edit) != self.state.game_exe {
                set_text(c.dir_edit, &self.state.game_exe);
            }
            if get_text(c.prog_edit) != self.state.game_program {
                set_text(c.prog_edit, &self.state.game_program);
            }
            SendMessageW(c.check_updates, BM_SETCHECK, if self.state.check_updates { 1 } else { 0 }, 0);
            SendMessageW(c.close_after, BM_SETCHECK, if self.state.close_after_start { 1 } else { 0 }, 0);
            SendMessageW(c.original_bugs, BM_SETCHECK, if self.state.original_bugs { 1 } else { 0 }, 0);

            SendMessageW(c.list, LVM_DELETEALLITEMS, 0, 0);
            for (i, row) in rows.iter().enumerate() {
                list_add(c.list, i as i32, &row.label, &row.description, row.enabled);
            }
            if !rows.is_empty() {
                list_select(c.list, cursor.min(rows.len() - 1) as i32);
            }

            let settings = rows.get(cursor).map(|r| r.settings.clone()).unwrap_or_default();
            set_text(
                c.settings_label,
                if settings.is_empty() {
                    "Settings: this mod has none."
                } else {
                    "Settings of the selected mod (used while it is enabled):"
                },
            );
            for (i, row) in c.settings.iter().enumerate() {
                match settings.get(i) {
                    Some(setting) => {
                        set_text(row.label, setting.label);
                        ShowWindow(row.label, 5);
                        match setting.kind {
                            SettingKind::Check => {
                                ShowWindow(row.choice, SW_HIDE);
                                ShowWindow(row.number, SW_HIDE);
                                ShowWindow(row.check, 5);
                                set_text(row.check, &format!("{} (on / off)", setting.label));
                                SendMessageW(
                                    row.check,
                                    BM_SETCHECK,
                                    if setting.value.eq_ignore_ascii_case("true") { 1 } else { 0 },
                                    0,
                                );
                            }
                            SettingKind::Number => {
                                ShowWindow(row.choice, SW_HIDE);
                                ShowWindow(row.number, 5);
                                ShowWindow(row.check, SW_HIDE);
                                set_text(row.number, &setting.value);
                            }
                            SettingKind::Choice => {
                                ShowWindow(row.number, SW_HIDE);
                                ShowWindow(row.check, SW_HIDE);
                                ShowWindow(row.choice, 5);
                                SendMessageW(row.choice, CB_RESETCONTENT, 0, 0);
                                for v in setting.values {
                                    combo_add(row.choice, v);
                                }
                                if let Some(k) = setting.values.iter().position(|v| *v == setting.value) {
                                    SendMessageW(row.choice, CB_SETCURSEL, k, 0);
                                }
                            }
                        }
                    }
                    None => {
                        ShowWindow(row.label, SW_HIDE);
                        ShowWindow(row.choice, SW_HIDE);
                        ShowWindow(row.number, SW_HIDE);
                        ShowWindow(row.check, SW_HIDE);
                    }
                }
            }
            if !self.mods_mode {
                set_text(c.settings_label, "UI scale:");
                for row in &c.settings {
                    ShowWindow(row.label, SW_HIDE);
                    ShowWindow(row.choice, SW_HIDE);
                    ShowWindow(row.number, SW_HIDE);
                    ShowWindow(row.check, SW_HIDE);
                }
            }
            let status = if !self.mods_mode {
                if message.is_empty() { "Choose your original game's executable to select its data folder.".into() } else { message.clone() }
            } else if let Some(note) = &self.state.safe_mode {
                let log = Path::new(&note.crash_log).file_name().unwrap_or_default().to_string_lossy();
                format!("SAFE MODE: profile '{}' has crash log {log}; Play vanilla is the default.", note.profile)
            } else if message.is_empty() {
                support.message()
            } else {
                format!("{} | {}", support.message(), message)
            };
            set_text(c.status, &status);
        }
        UPDATING.with(|u| u.set(false));
        self.update_buttons();
    }

    fn update_buttons(&mut self) {
        let rows = self.state.rows();
        let cursor = self.state.cursor().min(rows.len().saturating_sub(1));
        let can_play = if self.mods_mode { self.state.can_play() } else {
            self.state.selected_game_exe().is_some() && self.state.exe_dir.join("game.exe").is_file()
        };
        let can_vanilla = self.state.can_play_vanilla();
        // SAFETY: live controls; EnableWindow only changes the enabled state.
        unsafe {
            enable(self.c.up, cursor > 0 && rows.len() > 1);
            enable(self.c.down, cursor + 1 < rows.len());
            enable(self.c.play, can_play);
            enable(self.c.play_vanilla, can_vanilla);
            let safe_mode = self.state.safe_mode.is_some();
            SendMessageW(self.c.play_vanilla, BM_SETSTYLE, if safe_mode { BS_DEFPUSHBUTTON } else { BS_PUSHBUTTON }, 1);
            SendMessageW(self.c.play, BM_SETSTYLE, if safe_mode { BS_PUSHBUTTON } else { BS_DEFPUSHBUTTON }, 1);
            enable(self.c.profile_delete, self.state.profile_name() != mods::VANILLA);
            enable(self.c.profile_rename, self.state.profile_name() != mods::VANILLA);
            enable(self.c.profile_reset, self.state.profile_name() != mods::VANILLA);
        }
    }

    /// Builds a plan from the fields and starts the game. `Mods` refuses a program without the layer;
    /// `Vanilla` needs only a selected executable and a program.
    fn play(&mut self, mode: LaunchMode) {
        self.read_fields();
        // Only Mods mode saves profile edits; the simple launcher updates shared settings only.
        if self.mods_mode { self.state.flush(); } else { self.state.save_settings(); }
        // The answer is read out of the program that is really about to start (a file read, never a run),
        // so a program that changed since the last look cannot be missed.
        let previous_program = self.state.game_program.clone();
        if !self.mods_mode { self.state.game_program.clear(); }
        let program_check = self.state.program();
        self.state.game_program = previous_program;
        if let Ok(program) = program_check {
            if self.mods_mode && (mode == LaunchMode::Mods || matches!(self.state.support, ModSupport::Unknown(_))) {
                if self.state.detected_path.as_ref() != Some(&program) {
                    self.state.detect_support(true);
                }
            }
        }
        let saved_program = self.state.game_program.clone();
        if !self.mods_mode { self.state.game_program.clear(); }
        let planned = self.state.launch_plan(mode);
        self.state.game_program = saved_program;
        match planned {
            Ok(plan) => {
                if let Err(e) = self.state.before_launch(mode) {
                    self.state.message = format!("Could not prepare safe-mode tracking: {e}");
                    self.sync();
                    return;
                }
                match launch::start(&plan) {
                Ok(()) => {
                    self.state.launch_succeeded(mode);
                    let profile = plan.profile.clone().unwrap_or_else(|| mods::VANILLA.to_string());
                    if self.state.close_after_start {
                        // SAFETY: the live window; DestroyWindow ends the message loop through WM_DESTROY.
                        unsafe { DestroyWindow(self.hwnd) };
                        return;
                    }
                    self.state.message = format!("Started {} (profile: {profile}).", plan.program.display());
                }
                Err(e) => {
                    self.state.launch_failed(mode);
                    self.state.message = e;
                }
                }
            },
            Err(e) => self.state.message = e,
        }
        self.sync();
    }

    fn on_command(&mut self, id: i32, code: u32) {
        if let Some((row, part)) = setting_row_of(id) {
            if (part == 1 && code == CBN_SELCHANGE) || (part == 2 && code == EN_KILLFOCUS) || (part == 3 && code == 0) {
                self.on_setting(row, part);
            }
            return;
        }
        match id {
            // The view-size choice: a list pick or a typed custom size, validated on the way out of the field.
            ID_VIEW_COMBO if code == CBN_SELCHANGE || code == CBN_KILLFOCUS || code == CBN_EDITCHANGE => {
                if UPDATING.with(Cell::get) {
                    return;
                }
                // SAFETY: the combo box is a live child control.
                let text = unsafe { get_text(self.c.view_combo) };
                match crate::settings::view_size_from_label(&text) {
                    Some(v) => {
                        if v != self.state.view_size {
                            self.state.view_size = v;
                            self.state.save_settings();
                            self.sync();
                            self.refresh_status();
                        }
                    }
                    None => {
                        // a size the game would refuse: say so and put the stored choice back
                        self.state.message = format!("View size {}: use e.g. 1920x1080 (larger than 1024x768)", text.trim());
                        self.sync();
                        self.refresh_status();
                    }
                }
            }
            // The hi-res view's UI scale (Auto / 1x / 2x): list-only, so a selection is always one of the offered factors.
            ID_UI_SCALE_COMBO if code == CBN_SELCHANGE => {
                if UPDATING.with(Cell::get) {
                    return;
                }
                // SAFETY: live combo box.
                let sel = unsafe { SendMessageW(self.c.ui_scale_combo, CB_GETCURSEL, 0, 0) };
                if let Some((_, v)) = usize::try_from(sel).ok().and_then(|i| crate::settings::UI_SCALES.get(i)) {
                    if *v != self.state.ui_scale {
                        self.state.ui_scale = (*v).to_string();
                        self.state.save_settings();
                        self.refresh_status();
                    }
                }
            }
            ID_PROFILE_COMBO if code == CBN_SELCHANGE => {
                // SAFETY: live combo box.
                let sel = unsafe { SendMessageW(self.c.profile_combo, CB_GETCURSEL, 0, 0) };
                if sel >= 0 {
                    if let Some(name) = self.state.profiles.get(sel as usize).cloned() {
                        if let Err(e) = self.state.switch_profile(&name) {
                            self.state.message = e;
                        }
                    }
                }
                self.sync();
            }
            ID_PROFILE_EXPORT => {
                if let Some(path) = unsafe { pick_profile(self.hwnd, true) } {
                    if let Err(e) = self.state.export_profile(Path::new(&path)) {
                        self.state.message = e;
                    }
                }
                self.sync();
            }
            ID_PROFILE_IMPORT => {
                if let Some(path) = unsafe { pick_profile(self.hwnd, false) } {
                    if let Err(e) = self.state.import_profile(Path::new(&path)) {
                        self.state.message = e;
                    }
                }
                self.sync();
            }
            ID_PROFILE_RESET => {
                self.pending_delete = None;
                if let Err(e) = self.state.reset_to_vanilla() {
                    self.state.message = e;
                }
                self.sync();
            }
            ID_PROFILE_NEW => {
                let typed = self.read_profile_name();
                let name = if typed.is_empty() { self.state.next_profile_name() } else { typed };
                if let Err(e) = self.state.create_profile(&name) {
                    self.state.message = e;
                }
                self.sync();
            }
            ID_PROFILE_RENAME => {
                let from = self.state.profile_name().to_string();
                let to = self.read_profile_name();
                if let Err(e) = self.state.rename_profile(&from, &to) {
                    self.state.message = e;
                }
                self.sync();
            }
            ID_PROFILE_DELETE => {
                let name = self.state.profile_name().to_string();
                if self.pending_delete.as_deref() == Some(name.as_str()) {
                    self.pending_delete = None;
                    if let Err(e) = self.state.delete_profile(&name) {
                        self.state.message = e;
                    }
                } else {
                    self.pending_delete = Some(name.clone());
                    self.state.message = format!("Press Delete again to remove profile '{name}'.");
                }
                self.sync();
            }
            ID_UP | ID_DOWN => {
                let delta = if id == ID_UP { -1 } else { 1 };
                if let Err(e) = self.state.move_cursor(delta) {
                    self.state.message = e;
                }
                self.sync();
            }
            ID_GAME_EXE if code == EN_CHANGE => {
                self.read_fields();
                self.update_buttons();
            }
            ID_GAME_EXE if code == EN_KILLFOCUS => {
                self.read_fields();
                self.state.save_settings();
                self.refresh_status();
            }
            ID_GAME_PROG if code == EN_CHANGE => {
                self.read_fields();
                self.state.message.clear();
                self.state.detected_path = None;
                self.state.support = ModSupport::Unknown("the game program changed; finish the path to check it".into());
                self.refresh_status();
                self.update_buttons();
            }
            ID_GAME_PROG if code == EN_KILLFOCUS => {
                self.read_fields();
                self.state.detect_support(true);
                self.state.save_settings();
                self.refresh_status();
                self.update_buttons();
            }
            ID_BROWSE_DIR => {
                // SAFETY: the live owner window; the picker's own COM apartment was initialised in run().
                if let Some(path) = unsafe { pick_game_executable(self.hwnd) } {
                    self.state.game_exe = path;
                    self.state.message.clear();
                    self.state.save_settings();
                    self.sync();
                }
            }
            ID_BROWSE_PROG => {
                // SAFETY: the live owner window; the picker's own COM apartment was initialised in run().
                if let Some(path) = unsafe { pick_program(self.hwnd) } {
                    self.state.game_program = path;
                    self.state.message.clear();
                    self.state.detect_support(true);
                    self.sync();
                }
            }
            ID_CHECK_UPDATES => {
                self.state.check_updates = unsafe { SendMessageW(self.c.check_updates, BM_GETCHECK, 0, 0) } as usize == BST_CHECKED;
                self.state.save_settings();
            }
            ID_UPDATE_BUTTON => unsafe {
                ShellExecuteW(self.hwnd, wide("open").as_ptr(), wide(crate::update::release_page()).as_ptr(), null(), null(), SW_SHOW);
            },
            ID_CLOSE_AFTER => {
                // SAFETY: live check box.
                let checked = unsafe { SendMessageW(self.c.close_after, BM_GETCHECK, 0, 0) } as usize == BST_CHECKED;
                self.state.close_after_start = checked;
                self.state.save_settings();
            }
            ID_ORIGINAL_BUGS => {
                // SAFETY: live check box.
                self.state.original_bugs = unsafe { SendMessageW(self.c.original_bugs, BM_GETCHECK, 0, 0) } as usize == BST_CHECKED;
                self.state.save_settings();
            }
            ID_PLAY => self.play(if self.mods_mode { LaunchMode::Mods } else { LaunchMode::Vanilla }),
            ID_PLAY_VANILLA => self.play(LaunchMode::Vanilla),
            _ => {}
        }
    }

    fn on_setting(&mut self, row: usize, part: i32) {
        let settings = self.state.cursor_settings();
        let Some(setting) = settings.get(row) else { return };
        let key = setting.key;
        // SAFETY: the controls of this row are live children; the item text is copied out.
        let value = unsafe {
            match part {
                1 => {
                    let sel = SendMessageW(self.c.settings[row].choice, CB_GETCURSEL, 0, 0);
                    (sel >= 0).then(|| combo_item(self.c.settings[row].choice, sel as usize))
                }
                2 => Some(get_text(self.c.settings[row].number)),
                3 => {
                    let checked = SendMessageW(self.c.settings[row].check, BM_GETCHECK, 0, 0) as usize == BST_CHECKED;
                    Some(if checked { "true".to_string() } else { "false".to_string() })
                }
                _ => None,
            }
        };
        if let Some(value) = value {
            let index = self.state.cursor();
            if let Err(e) = self.state.set_setting(index, key, &value) {
                self.state.message = e;
            }
            self.sync();
        }
    }

    /// A check box in the list was clicked, or the selection moved.
    fn on_item_changed(&mut self) {
        let rows = self.state.rows();
        let mut changed: Vec<(usize, bool)> = Vec::new();
        // SAFETY: live list view; the calls only read item state.
        unsafe {
            for (i, row) in rows.iter().enumerate() {
                if list_checked(self.c.list, i as i32) != row.enabled {
                    changed.push((i, !row.enabled));
                }
            }
            if !changed.is_empty() {
                for (i, enabled) in changed {
                    if let Err(e) = self.state.set_enabled(i, enabled) {
                        self.state.message = e;
                        break;
                    }
                }
                self.sync();
                return;
            }
            let selected = SendMessageW(self.c.list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
            if selected >= 0 && selected as usize != self.state.cursor() {
                self.state.select(selected as usize);
                self.sync();
            }
        }
    }

    /// Enter on the focused mod list ticks / unticks the selected row (the hint promises it).
    fn enter_pressed(&mut self) -> i32 {
        // SAFETY: GetFocus returns this thread's focused window or null; the list may not have it.
        if unsafe { GetFocus() } != self.c.list {
            return 0;
        }
        if let Err(e) = self.state.toggle_cursor() {
            self.state.message = e;
        }
        self.sync();
        1
    }

    /// Space is handled by the list view itself (it toggles its check box); this only swallows the key so
    /// it does not scroll the list.
    fn space_pressed(&mut self) -> i32 {
        // SAFETY: a read of this thread's focused window.
        i32::from(unsafe { GetFocus() } == self.c.list)
    }

    fn save_and_close(&mut self) {
        self.read_fields();
        self.state.save_settings();
        // SAFETY: the live window; WM_DESTROY follows.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

fn set_min_track(lp: LPARAM, dpi: u32, mods_mode: bool) {
    // SAFETY: for WM_GETMINMAXINFO, lpParam points to a writable MINMAXINFO.
    unsafe {
        if let Some(mm) = (lp as *mut MINMAXINFO).as_mut() {
            let (min_w, min_h) = if mods_mode { (crate::layout::MIN_W, crate::layout::MIN_H) } else { (520, 280) };
            let (w, h) = (scaled(min_w, dpi), scaled(min_h, dpi));
            // Leave room for the window frame and the title bar.
            mm.min_track = POINT { x: w + scaled(16, dpi), y: h + scaled(40, dpi) };
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wp == UPDATE_TIMER => {
            with_app(|a| a.poll_update());
            0
        }
        WM_SIZE => {
            with_app(|a| a.relayout());
            0
        }
        WM_GETMINMAXINFO => {
            let (dpi, mods_mode) = with_app(|a| (a.dpi, a.mods_mode)).unwrap_or((96, true));
            set_min_track(lp, dpi, mods_mode);
            0
        }
        WM_DPICHANGED => {
            let dpi = (wp & 0xFFFF) as u32;
            // SAFETY: for WM_DPICHANGED, lpParam points to the suggested window rectangle.
            if let Some(r) = (lp as *const RECT).as_ref() {
                SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            with_app(|a| {
                a.dpi = dpi.max(48);
                a.relayout();
            });
            0
        }
        WM_COMMAND => {
            if !UPDATING.with(|u| u.get()) {
                let id = (wp & 0xFFFF) as i32;
                let code = ((wp >> 16) & 0xFFFF) as u32;
                with_app(|a| a.on_command(id, code));
            }
            0
        }
        WM_NOTIFY => {
            if !UPDATING.with(|u| u.get()) {
                // SAFETY: for WM_NOTIFY, lpParam points to an NMHDR-headed notification.
                let hdr = (lp as *const NMHDR).as_ref().map(|h| (h.id_from, h.code));
                if let Some((id_from, code)) = hdr {
                    if id_from == ID_LIST as usize && code == LVN_GETINFOTIPW {
                        // SAFETY: this notification carries a writable NMLVGETINFOTIPW and buffer.
                        if let Some(info) = (lp as *mut NMLVGETINFOTIPW).as_mut() {
                            if info.item >= 0 && info.text_max > 0 && !info.text.is_null() {
                                let description = with_app(|a| {
                                    a.state.rows().get(info.item as usize).map(|row| row.description.clone())
                                }).flatten();
                                if let Some(description) = description {
                                    let dst = std::slice::from_raw_parts_mut(info.text, info.text_max as usize);
                                    write_infottip(&description, dst);
                                }
                            }
                        }
                    } else if code as i32 == -101 {
                        // LVN_FIRST - 1: an item's state or selection changed.
                        with_app(|a| a.on_item_changed());
                    }
                }
            }
            0
        }
        WM_KEYDOWN if wp == VK_ESCAPE => {
            with_app(|a| a.save_and_close());
            0
        }
        WM_KEYDOWN if wp == VK_RETURN => with_app(|a| a.enter_pressed()).unwrap_or(0) as isize,
        WM_KEYDOWN if wp == VK_SPACE => with_app(|a| a.space_pressed()).unwrap_or(0) as isize,
        WM_CLOSE => {
            with_app(|a| a.save_and_close());
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn create_window(title: &str, show: bool, off_screen: bool, dpi: u32, mods_mode: bool) -> Result<HWND, String> {
    dpi_aware();
    let class = wide(CLASS_NAME);
    let title = wide(title);
    // SAFETY: plain Win32 calls with live, NUL-terminated strings and fully initialised structs.
    unsafe {
        let inst = GetModuleHandleW(null());
        if !CLASS_REGISTERED.with(|c| c.get()) {
            let wc = WNDCLASSEXW {
                cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfn_wnd_proc: wnd_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: inst,
                h_icon: LoadIconW(inst, 1usize as *const u16),
                h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
                hbr_background: (16 + 1) as HANDLE, // COLOR_BTNFACE + 1: the dialog grey
                lpsz_menu_name: null(),
                lpsz_class_name: class.as_ptr(),
                h_icon_sm: LoadIconW(inst, 1usize as *const u16),
            };
            if RegisterClassExW(&wc) == 0 {
                return Err("could not register the window class".into());
            }
            CLASS_REGISTERED.with(|c| c.set(true));
        }
        let font = CreateFontW(
            -scaled(15, dpi),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            wide("Segoe UI").as_ptr(),
        );
        if FONT.with(|f| f.get()).is_null() {
            FONT.with(|f| f.set(font));
        }
        let (min_w, min_h) = if mods_mode { (crate::layout::MIN_W, crate::layout::MIN_H) } else { (520, 280) };
        let mut rc = RECT { left: 0, top: 0, right: scaled(min_w, dpi), bottom: scaled(min_h, dpi) };
        AdjustWindowRectEx(&mut rc, WS_OVERLAPPEDWINDOW, 0, 0);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let (x, y) = if off_screen { (-32_000, -32_000) } else { (CW_USEDEFAULT, CW_USEDEFAULT) };
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            inst,
            null_mut(),
        );
        if hwnd.is_null() {
            return Err(format!("could not create the window: {}", std::io::Error::last_os_error()));
        }
        if show {
            ShowWindow(hwnd, if off_screen { SW_SHOWNOACTIVATE } else { SW_SHOW });
            UpdateWindow(hwnd);
            if !off_screen {
                SetForegroundWindow(hwnd);
            }
        }
        Ok(hwnd)
    }
}

/// The window title (the app's name and what it is).
pub fn title() -> &'static str {
    TITLE
}

/// The profiles directory the launcher uses: `OPEN_GOC_MODS_DIR` when set (checks / tests), else the
/// game's own default (`%LOCALAPPDATA%/OpenGOC/mods/profiles`).
fn profiles_dir() -> PathBuf {
    std::env::var_os("OPEN_GOC_MODS_DIR").map(PathBuf::from).unwrap_or_else(mods::profiles_dir)
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Opens the window and runs until it closes.
pub fn run(mods_mode: bool) -> Result<(), String> {
    // SAFETY: Win32 common controls and file selection use no game-specific state.
    // SAFETY: an apartment-threaded COM initialisation on this thread, undone after the loop.
    unsafe { CoInitializeEx(null_mut(), 2) };
    let settings_path = crate::settings::default_path();
    let mut settings = LauncherSettings::load(&settings_path);
    const GAME_KEY: &str = r"SOFTWARE\OpenGOC";
    settings.sync_city_rules(
        |key| platform::registry::read_dword(GAME_KEY, key),
        |key, value| {
            if !platform::registry::write_dwords(GAME_KEY, &[(key, value)]) {
                eprintln!("Could not restore the new-game setting {key}");
            }
        },
    );
    settings.game_exe = launch::initial_game_exe(&settings.game_exe);
    let bundle_dir = exe_dir();
    if mods_mode && launch::clean_path(&settings.game_program).is_empty() {
        if let Some(program) = launch::bundled_mod_program(&bundle_dir) {
            settings.game_program = program.to_string_lossy().into_owned();
        }
    }
    let state = LauncherState::new(mods::default_registry(), profiles_dir(), bundle_dir, &settings, settings_path);
    let app = App::new(state, mods_mode);
    APP.with(|a| *a.borrow_mut() = Some(app));
    let result = (|| -> Result<(), String> {
        let title = if mods_mode { "OpenGOC Mods" } else { "OpenGOC" };
        let hwnd = create_window(title, true, false, system_dpi(), mods_mode)?;
        with_app(|a| {
            a.hwnd = hwnd;
            a.dpi = window_dpi(hwnd);
            a.fit_minimum();
            a.create_controls();
            a.sync();
        });
        with_app(|a| a.start_update_check(None));
        // The probe runs after the window is up, so the first frame is immediate.
        if mods_mode { with_app(|a| { a.state.detect_support(false); a.sync(); }); }
        // SAFETY: a standard message loop on this thread; `msg` is plain data.
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            loop {
                let r = GetMessageW(&mut msg, null_mut(), 0, 0);
                if r <= 0 {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            CoUninitialize();
        }
        Ok(())
    })();
    APP.with(|a| *a.borrow_mut() = None);
    result
}

unsafe fn capture_client(hwnd: HWND) -> Option<(Vec<u32>, i32, i32)> {
    let mut rc = RECT::default();
    if GetClientRect(hwnd, &mut rc) == 0 {
        return None;
    }
    let (w, h) = (rc.right, rc.bottom);
    if w <= 0 || h <= 0 {
        return None;
    }
    let screen = GetDC(hwnd);
    if screen.is_null() {
        return None;
    }
    let dc = CreateCompatibleDC(screen);
    let bmp = CreateCompatibleBitmap(screen, w, h);
    if dc.is_null() || bmp.is_null() {
        if !dc.is_null() {
            DeleteDC(dc);
        }
        ReleaseDC(hwnd, screen);
        return None;
    }
    let old = SelectObject(dc, bmp);
    let printed = PrintWindow(hwnd, dc, 1); // PW_CLIENTONLY
    if printed == 0 {
        // The documented fallback: ask the window and its children to print themselves.
        SendMessageW(hwnd, WM_PRINT, dc as usize, (PRF_CLIENT | PRF_ERASEBKGND | PRF_CHILDREN) as isize);
    }
    let mut pixels = vec![0u32; (w * h) as usize];
    let mut bi = BITMAPINFO {
        header: BITMAPINFOHEADER {
            size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            width: w,
            height: -h,
            planes: 1,
            bit_count: 32,
            compression: BI_RGB,
            size_image: 0,
            x_ppm: 0,
            y_ppm: 0,
            clr_used: 0,
            clr_important: 0,
        },
        colors: [0],
    };
    let got = GetDIBits(dc, bmp, 0, h as u32, pixels.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    ReleaseDC(hwnd, screen);
    (got == h).then_some((pixels, w, h))
}

fn env_has_value(dump: &str, key: &str, value: &str) -> bool {
    dump.lines()
        .filter_map(|line| line.split_once('='))
        .any(|(k, v)| k.eq_ignore_ascii_case(key) && v.eq_ignore_ascii_case(value))
}

fn vanilla_self_test() -> Result<Vec<String>, String> {
    let root = std::env::temp_dir().join(format!("opengoc-vanilla-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bundle = root.join("bundle");
    let install = root.join("install");
    std::fs::create_dir_all(&bundle).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&install).map_err(|e| e.to_string())?;
    std::fs::write(bundle.join("game.exe"), b"test program").map_err(|e| e.to_string())?;
    let selected = install.join("original.exe");
    std::fs::write(&selected, b"selected data executable").map_err(|e| e.to_string())?;
    let settings_path = crate::settings::settings_path(&root);
    let settings = LauncherSettings {
        game_exe: selected.to_string_lossy().into_owned(),
        view_size: "1920x1080".into(),
        ui_scale: "2".into(),
        original_bugs: true,
        ..LauncherSettings::default()
    };
    settings.save(&settings_path)?;
    let loaded = LauncherSettings::load(&settings_path);
    if loaded.game_exe != settings.game_exe || loaded.view_size != settings.view_size
        || loaded.ui_scale != settings.ui_scale || loaded.original_bugs != settings.original_bugs {
        return Err("shared executable and display settings did not round-trip".into());
    }
    let state = LauncherState::new(mods::default_registry(), root.join("profiles"), bundle.clone(), &loaded, settings_path);
    let plan = state.launch_plan(LaunchMode::Vanilla)?;
    let expected_args = vec![
        "--game-exe".to_string(),
        selected.to_string_lossy().into_owned(),
        "--game-dir".to_string(),
        install.to_string_lossy().into_owned(),
        "--view-size".to_string(),
        "1920x1080".to_string(),
        "--ui-scale".to_string(),
        "2".to_string(),
        "--original-bugs".to_string(),
    ];
    if plan.program != bundle.join("game.exe")
        || plan.args != expected_args
        || plan.working_dir != launch::user_data_dir()
        || !plan.env.is_empty()
        || plan.profile.is_some()
    {
        return Err("vanilla launch plan changed its program, arguments, environment, or per-user working directory".into());
    }
    Ok(vec![
        "self-test: selected executable and display settings round-trip".into(),
        "self-test: vanilla launch command preserves --game-exe/--game-dir and per-user cwd".into(),
        format!("self-test: vanilla cwd {}", plan.working_dir.display()),
        format!("self-test: vanilla command {}", launch::command_line(&plan)),
        "self-test: simple launcher selects bundled game.exe for vanilla play".into(),
        "self-test: ok".into(),
    ])
}

/// The headless self-test: a temporary profile folder with two custom profiles, scripted edits, then
/// the real window built off-screen, one frame captured into `png` (when given) and a few checks. The
/// user's real configuration is never read or written (the temp folder stands in for it).
pub fn self_test(mods_mode: bool, png: Option<&Path>) -> Result<Vec<String>, String> {
    let response = std::env::var("OPENGOC_UPDATE_TEST_RESPONSE")
        .unwrap_or_else(|_| r#"{"tag_name":"999.0.0"}"#.to_string());
    if crate::update::check(false, Some(&response)).is_some() {
        return Err("self-test: FAILED disabled update check".into());
    }
    let update = crate::update::check(true, Some(&response));
    let mut lines = if mods_mode { mods_self_test(png, &response, update.as_deref())? } else { vanilla_self_test()? };
    lines.push(format!("self-test: fake update response: {}", update.as_deref().unwrap_or("no newer release")));
    lines.push("self-test: disabled update check and fake response use no network".into());
    Ok(lines)
}

fn mods_self_test(png: Option<&Path>, response: &str, update: Option<&str>) -> Result<Vec<String>, String> {
    use mods::profile::{self, ModEntry, Profile};

    let mut lines = Vec::new();
    let root = std::env::temp_dir().join(format!("opengoc-launcher-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("mods").join("profiles");
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let settings_path = crate::settings::settings_path(&root);

    // A profile with two mods enabled and one setting, so the list, the boxes and a settings row are real.
    let mut custom = Profile { name: mods::CUSTOM.to_string(), entries: Vec::new() };
    custom.entries.push(ModEntry { id: "minimap".into(), enabled: true, settings: Default::default() });
    custom.entries.push(ModEntry { id: "unitinfo".into(), enabled: false, settings: Default::default() });
    custom.set_setting("minimap", "scale", "3");
    profile::save(&dir, &custom).map_err(|e| e.to_string())?;
    let second = Profile { name: "second".into(), entries: Vec::new() };
    profile::save(&dir, &second).map_err(|e| e.to_string())?;

    let settings = LauncherSettings {
        game_exe: String::new(),
        game_program: String::new(),
        profile: mods::CUSTOM.to_string(),
        close_after_start: false,
        check_updates: false,
        original_bugs: false,
        view_size: String::new(),
        ui_scale: String::new(),
        ..LauncherSettings::default()
    };
    // A selected install executable and an OpenGOC program exist, so Play states are exercised without starting a game.
    let fake_game = root.join("bundle");
    std::fs::create_dir_all(&fake_game).map_err(|e| e.to_string())?;
    std::fs::write(fake_game.join("game.exe"), b"not a game").map_err(|e| e.to_string())?;
    let fake_install = root.join("install");
    std::fs::create_dir_all(&fake_install).map_err(|e| e.to_string())?;
    let fake_exe = fake_install.join("selected.exe");
    std::fs::write(&fake_exe, b"not a game").map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    std::fs::create_dir_all(root.join("crash-logs")).map_err(|e| e.to_string())?;
    std::fs::write(crate::safe_mode::marker_path(&dir), format!("timestamp={now}\nprofile=custom\n")).map_err(|e| e.to_string())?;
    std::fs::write(root.join("crash-logs").join(format!("crash-{}-{}.log", now + 1, std::process::id())), "OpenGOC panic report\nMods profile: custom\n").map_err(|e| e.to_string())?;
    let mut state = LauncherState::new(mods::default_registry(), dir.clone(), fake_game.clone(), &settings, settings_path.clone());
    state.game_exe = fake_exe.to_string_lossy().into_owned();
    if state.safe_mode.as_ref().is_some_and(|notice| notice.profile == "custom") {
        lines.push("self-test: matching mod crash enables safe mode".into());
    } else {
        lines.push("self-test: FAILED matching mod crash did not enable safe mode".into());
    }
    // The captured UX frame simulates a plain build so the explicit no-support status is visible; no game runs.
    state.support = ModSupport::No;

    // Scripted edits: everything the buttons do, without a mouse.
    let fail = |what: &str, e: String, lines: &mut Vec<String>| lines.push(format!("self-test: FAILED {what}: {e}"));
    if let Err(e) = state.switch_profile(mods::CUSTOM) {
        fail("switch to custom", e, &mut lines);
    }
    let minimap = state.rows().iter().position(|r| r.id == "minimap");
    if let Some(i) = minimap {
        state.select(i);
        if let Err(e) = state.set_enabled(i, false) {
            fail("disable minimap", e, &mut lines);
        }
        if let Err(e) = state.set_enabled(i, true) {
            fail("enable minimap", e, &mut lines);
        }
        if let Err(e) = state.set_setting(i, "scale", "2") {
            fail("set minimap scale", e, &mut lines);
        }
        if let Err(e) = state.move_cursor(-1) {
            fail("move minimap up", e, &mut lines);
        }
        state.select(i);
    }
    if let Err(e) = state.create_profile("self-test-new") {
        fail("create a profile", e, &mut lines);
    }
    if let Err(e) = state.rename_profile("self-test-new", "self-test-renamed") {
        fail("rename it", e, &mut lines);
    }
    if let Err(e) = state.delete_profile("self-test-renamed") {
        fail("delete it", e, &mut lines);
    }
    // A missing profile falls back to vanilla, then the script goes back to the custom one.
    if let Err(e) = state.switch_profile("does-not-exist") {
        fail("switch to a missing profile", e, &mut lines);
    }
    if state.profile_name() != mods::VANILLA {
        lines.push("self-test: FAILED the missing profile did not fall back to vanilla".into());
    }
    let custom_before_reset = std::fs::read(dir.join("custom.toml")).unwrap_or_default();
    if let Err(e) = state.reset_to_vanilla() {
        fail("reset to vanilla", e, &mut lines);
    }
    if state.profile_name() != mods::VANILLA
        || std::fs::read(dir.join("custom.toml")).unwrap_or_default() != custom_before_reset
    {
        lines.push("self-test: FAILED reset to vanilla changed or did not select the empty baseline".into());
    } else {
        lines.push("self-test: reset to vanilla kept the custom profile unchanged".into());
    }
    if let Err(e) = state.switch_profile(mods::CUSTOM) {
        fail("switch back to custom", e, &mut lines);
    }
    let export_path = root.join("shared-profile.toml");
    if let Err(e) = state.export_profile(&export_path) {
        fail("export profile", e, &mut lines);
    }
    let import_path = root.join("incoming-profile.toml");
    if std::fs::write(&import_path, "# mods profile \"friend\"\n[minimap]\nenabled = true\n[not-installed]\nenabled = true\n").is_err() {
        fail("write import fixture", "could not write fixture".into(), &mut lines);
    } else if let Err(e) = state.import_profile(&import_path) {
        fail("import profile", e, &mut lines);
    } else if !state.message.contains("not-installed") || state.profile_name() != "imported" {
        fail("import profile notice", "unknown mod id was not reported or new profile was not selected".into(), &mut lines);
    } else {
        lines.push("self-test: profile export/import validated data and reported unknown ids".into());
    }
    if let Err(e) = state.switch_profile(mods::CUSTOM) {
        fail("restore custom after import", e, &mut lines);
    }
    state.game_exe = fake_exe.to_string_lossy().into_owned();
    state.save_settings();
    let settings_reloaded = LauncherSettings::load(&settings_path);
    if settings_reloaded.profile != mods::CUSTOM {
        lines.push("self-test: FAILED the launcher's settings file did not keep the profile".into());
    }
    if settings_reloaded.original_bugs != state.original_bugs {
        lines.push("self-test: FAILED the original-behavior checkbox did not persist".into());
    }
    if settings_reloaded.game_exe != fake_exe.to_string_lossy().into_owned() {
        lines.push("self-test: FAILED the launcher's settings file did not keep the selected executable".into());
    }
    let plan = state.launch_plan(LaunchMode::Vanilla).map(|p| launch::command_line(&p)).unwrap_or_default();
    if !plan.contains("--game-exe") || !plan.contains(&fake_exe.to_string_lossy().into_owned()) {
        lines.push("self-test: FAILED the launch command line lost --game-exe".into());
    }

    // The window: built for real, off-screen, one frame captured.
    // SAFETY: an apartment-threaded COM initialisation for the pickers, undone at the end.
    unsafe { CoInitializeEx(null_mut(), 2) };
    let app = App::new(state, true);
    APP.with(|a| *a.borrow_mut() = Some(app));
    let hwnd = create_window(TITLE, false, true, 96, true)?;
    with_app(|a| {
        a.hwnd = hwnd;
        a.dpi = window_dpi(hwnd);
        a.fit_minimum();
        a.create_controls();
        a.sync();
    });
    let disabled_started = with_app(|a| {
        a.start_update_check(Some(response.to_string()));
        a.update_receiver.is_some()
    }).unwrap_or(true);
    if disabled_started { lines.push("self-test: FAILED disabled update spawned a check".into()); }
    with_app(|a| {
        a.state.check_updates = true;
        a.start_update_check(Some(response.to_string()));
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while with_app(|a| { a.poll_update(); a.update_receiver.is_some() }).unwrap_or(false)
        && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (pending, shown) = with_app(|a| (a.update_receiver.is_some(), unsafe { get_text(a.c.update_line) }))
        .unwrap_or((true, String::new()));
    let expected = update.map(|v| format!("OpenGOC {v} is available")).unwrap_or_default();
    if pending || shown != expected {
        lines.push("self-test: FAILED background fake update notification".into());
    } else {
        lines.push("self-test: background fake update notification verified".into());
    }
    let default_style = with_app(|a| unsafe { GetWindowLongW(a.c.play_vanilla, GWL_STYLE) as u32 & BS_TYPEMASK })
        .unwrap_or_default();
    if default_style == BS_DEFPUSHBUTTON as u32 {
        lines.push("self-test: safe mode sets Play vanilla as the default button".into());
    } else {
        lines.push(format!("self-test: FAILED safe-mode Play vanilla button type is {default_style}, expected default push button"));
    }
    let safe_note = with_app(|a| unsafe { get_text(a.c.status) }).unwrap_or_default();
    if !safe_note.contains("SAFE MODE") {
        lines.push("self-test: FAILED safe-mode note was not shown".into());
    }
    // SAFETY: the live window is shown off-screen (not visible on any monitor) so its controls paint.
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd);
    }
    let rows = with_app(|a| a.state.rows().len()).unwrap_or(0);
    let enabled = with_app(|a| a.state.rows().iter().filter(|r| r.enabled).count()).unwrap_or(0);
    let settings_rows = with_app(|a| a.state.cursor_settings().len()).unwrap_or(0);
    let profiles = with_app(|a| a.state.profiles.len()).unwrap_or(0);
    let play_modes = with_app(|a| (!a.state.can_play(), a.state.can_play_vanilla())).unwrap_or((false, false));
    if !play_modes.0 || !play_modes.1 {
        lines.push("self-test: FAILED simulated plain-build status did not leave only vanilla Play available".into());
    } else {
        lines.push("self-test: simulated plain build disables mod Play and leaves vanilla Play available".into());
    }
    lines.push(format!("self-test: profiles {profiles}, mods {rows}, enabled {enabled}, settings rows {settings_rows}"));
    lines.push(format!("self-test: launch command: {plan}"));
    match launch::resolve_program("", &exe_dir()) {
        Ok(p) => {
            let support = launch::detect_support(&p);
            lines.push(format!("self-test: game program next to this launcher: {}", p.display()));
            lines.push(format!("self-test: its mod-support answer: {}", support.message()));
        }
        Err(e) => lines.push(format!("self-test: game program next to this launcher: none ({e})")),
    }

    // The controls really carry the state (a list view's check boxes are its own copy) ...
    let (matching, checked, images) = with_app(|a| {
        let rows = a.state.rows();
        let mut matching = 0;
        let mut images = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            // SAFETY: the live list control.
            let state = unsafe { SendMessageW(a.c.list, LVM_GETITEMSTATE, i as usize, LVIS_STATEIMAGEMASK as isize) } as u32;
            images.push(((state >> 12) & 0xF).to_string());
            if unsafe { list_checked(a.c.list, i as i32) } == row.enabled {
                matching += 1;
            }
        }
        (matching, rows.iter().filter(|r| r.enabled).count(), images.join(","))
    })
    .unwrap_or((0, 0, String::new()));
    lines.push(format!("self-test: list state images {images} (2 = ticked)"));
    lines.push(format!("self-test: list check boxes match the state {matching}/{rows} ({checked} ticked)"));
    if matching != rows {
        lines.push("self-test: FAILED a list check box does not match the state".into());
    }
    // ... and every control of the bottom row lies inside the client area (the DPI-scaled layout).
    // SAFETY: the live window and its live child controls.
    let bottom_inside = unsafe {
        let mut client = RECT::default();
        let mut play = RECT::default();
        let mut origin = POINT::default();
        let mut inside = false;
        if GetClientRect(hwnd, &mut client) != 0 && GetWindowRect(with_app(|a| a.c.play).unwrap_or(null_mut()), &mut play) != 0 && ClientToScreen(hwnd, &mut origin) != 0 {
            let (x, y) = (play.left - origin.x, play.top - origin.y);
            let (w, h) = (play.right - play.left, play.bottom - play.top);
            inside = x >= 0 && y >= 0 && x + w <= client.right && y + h <= client.bottom;
            lines.push(format!("self-test: Play button at {x},{y} {w}x{h} in a {}x{} client", client.right, client.bottom));
        }
        inside
    };
    if !bottom_inside {
        lines.push("self-test: FAILED the Play button is outside the client area".into());
    }

    // SAFETY: the capture allocates its own DCs and reads the frame back before the window is destroyed.
    let captured = unsafe { capture_client(hwnd) };
    match captured {
        Some((pixels, w, h)) => {
            let colours = {
                let mut seen: Vec<u32> = Vec::new();
                for &p in &pixels {
                    if !seen.contains(&p) {
                        seen.push(p);
                        if seen.len() > 64 {
                            break;
                        }
                    }
                }
                seen.len()
            };
            lines.push(format!("self-test: frame {w}x{h}, {colours}+ distinct colours"));
            if let Some(path) = png {
                let bytes = platform::png::encode(&pixels, w as usize, h as usize);
                std::fs::write(path, &bytes).map_err(|e| format!("could not write {}: {e}", path.display()))?;
                lines.push(format!("self-test: png {} bytes -> {}", bytes.len(), path.display()));
            }
            if colours < 3 {
                lines.push("self-test: FAILED the captured frame looks blank".into());
            }
        }
        None => lines.push("self-test: FAILED the frame could not be captured".into()),
    }
    // The start path, for real: `cmd.exe /c set` writes the environment `launch::start` built, so the
    // profile override and the process start are checked without starting the game.
    // A relative name on purpose: the command line stays free of quotes (cmd.exe has its own quoting
    // rules), and the file landing in the plan's working directory proves that directory was used.
    let env_file = root.join("started-environment.txt");
    let cmd = PathBuf::from(std::env::var_os("COMSPEC").unwrap_or_else(|| r"C:\Windows\System32\cmd.exe".into()));
    if cmd.is_file() {
        let start_plan = LaunchPlan {
            program: cmd.clone(),
            args: vec!["/c".to_string(), "set > started-environment.txt".to_string()],
            env: launch::extra_env(LaunchMode::Mods, "custom", Some(&dir)),
            working_dir: root.clone(),
            profile: Some("custom".to_string()),
        };
        match launch::start(&start_plan) {
            Ok(()) => {
                let mut seen = String::new();
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
                loop {
                    if let Ok(contents) = std::fs::read_to_string(&env_file) {
                        seen = contents;
                        if env_has_value(&seen, "OPEN_GOC_MODS_PROFILE", "custom")
                            && env_has_value(&seen, "OPEN_GOC_MODS_DIR", &dir.to_string_lossy())
                        {
                            break;
                        }
                    }
                    if std::time::Instant::now() >= deadline {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                let has_profile = env_has_value(&seen, "OPEN_GOC_MODS_PROFILE", "custom");
                let has_dir = env_has_value(&seen, "OPEN_GOC_MODS_DIR", &dir.to_string_lossy());
                lines.push(format!(
                    "self-test: started {} with the profile override: {} lines, OPEN_GOC_MODS_PROFILE {} , OPEN_GOC_MODS_DIR {}",
                    cmd.display(),
                    seen.lines().count(),
                    if has_profile { "yes" } else { "NO" },
                    if has_dir { "yes" } else { "NO" }
                ));
                if !has_profile || !has_dir {
                    lines.push(format!(
                        "self-test: FAILED the started program did not see the expected profile / directory overrides after waiting: profile {}, directory {}",
                        if has_profile { "yes" } else { "NO" },
                        if has_dir { "yes" } else { "NO" }
                    ));
                }
            }
            Err(e) => lines.push(format!("self-test: FAILED the start path: {e}")),
        }
    } else {
        lines.push("self-test: start check skipped (no cmd.exe)".into());
    }
    // SAFETY: the live window of this thread; the message loop never started.
    unsafe { DestroyWindow(hwnd) };
    APP.with(|a| *a.borrow_mut() = None);
    // SAFETY: matches the CoInitializeEx above.
    unsafe { CoUninitialize() };
    if lines.iter().any(|l| l.contains("FAILED")) {
        lines.push(format!("self-test: temporary evidence retained at {}", root.display()));
        Err(lines.join("\n"))
    } else {
        let _ = std::fs::remove_dir_all(&root);
        lines.push("self-test: ok".into());
        Ok(lines)
    }

}

unsafe fn pick_game_executable(owner: HWND) -> Option<String> {
    let filter: Vec<u16> = "Executable files (*.exe)\0*.exe\0All files (*.*)\0*.*\0\0".encode_utf16().collect();
    let title = wide("Select your original game executable");
    let mut file = vec![0u16; 32_768];
    let mut ofn: OFNW = std::mem::zeroed();
    ofn.l_struct_size = std::mem::size_of::<OFNW>() as u32;
    ofn.hwnd_owner = owner;
    ofn.lpstr_filter = filter.as_ptr();
    ofn.n_filter_index = 1;
    ofn.lpstr_file = file.as_mut_ptr();
    ofn.n_max_file = file.len() as u32;
    ofn.lpstr_title = title.as_ptr();
    ofn.flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
    if GetOpenFileNameW(&mut ofn) == 0 {
        return None;
    }
    let len = file.iter().position(|&c| c == 0).unwrap_or(0);
    (len > 0).then(|| String::from_utf16_lossy(&file[..len]))
}

unsafe fn pick_profile(owner: HWND, save: bool) -> Option<String> {
    let filter: Vec<u16> = "OpenGOC mod profile (*.toml)\0*.toml\0All files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = wide(if save { "Export mod profile" } else { "Import mod profile" });
    let extension = wide("toml");
    let mut file = vec![0u16; 32_768];
    let mut ofn: OFNW = std::mem::zeroed();
    ofn.l_struct_size = std::mem::size_of::<OFNW>() as u32;
    ofn.hwnd_owner = owner;
    ofn.lpstr_filter = filter.as_ptr();
    ofn.n_filter_index = 1;
    ofn.lpstr_file = file.as_mut_ptr();
    ofn.n_max_file = file.len() as u32;
    ofn.lpstr_title = title.as_ptr();
    ofn.lpstr_def_ext = extension.as_ptr();
    ofn.flags = OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY
        | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    let chosen = if save { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) };
    if chosen == 0 {
        return None;
    }
    let len = file.iter().position(|&c| c == 0).unwrap_or(0);
    (len > 0).then(|| String::from_utf16_lossy(&file[..len]))
}

unsafe fn pick_program(owner: HWND) -> Option<String> {
    let filter: Vec<u16> = "Game program (game.exe)\0game.exe\0Programs (*.exe)\0*.exe\0All files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = wide("Select OpenGOC game.exe (the mods-enabled build)");
    let mut file = vec![0u16; 1024];
    let mut ofn: OFNW = std::mem::zeroed();
    ofn.l_struct_size = std::mem::size_of::<OFNW>() as u32;
    ofn.hwnd_owner = owner;
    ofn.lpstr_filter = filter.as_ptr();
    ofn.n_filter_index = 1;
    ofn.lpstr_file = file.as_mut_ptr();
    ofn.n_max_file = file.len() as u32;
    ofn.lpstr_title = title.as_ptr();
    ofn.flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_READONLY;
    if GetOpenFileNameW(&mut ofn) == 0 {
        return None;
    }
    let len = file.iter().position(|&c| c == 0).unwrap_or(0);
    (len > 0).then(|| String::from_utf16_lossy(&file[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_dump_check_waits_for_exact_override_values() {
        let dump = "PATH=C:\\Windows\\System32\r\nopen_goc_mods_profile=custom\r\nOPEN_GOC_MODS_DIR=C:\\profiles\\custom\r\n";
        assert!(env_has_value(dump, "OPEN_GOC_MODS_PROFILE", "custom"));
        assert!(env_has_value(dump, "OPEN_GOC_MODS_DIR", "c:\\Profiles\\CUSTOM"));
        assert!(!env_has_value(dump, "OPEN_GOC_MODS_PROFILE", "vanilla"));
        assert!(!env_has_value(dump, "OPEN_GOC_MODS_DIR", "C:\\profiles"));
    }

    #[test]
    fn infotip_is_nul_terminated_and_never_splits_a_surrogate_pair() {
        let mut full = [0xFFFF; 32];
        write_infottip("Unit info — 🚓", &mut full);
        let end = full.iter().position(|&u| u == 0).unwrap();
        assert_eq!(String::from_utf16(&full[..end]).unwrap(), "Unit info — 🚓");

        let mut short = [0xFFFF; 13];
        write_infottip("🚓xyz", &mut short);
        let end = short.iter().position(|&u| u == 0).unwrap();
        assert_eq!(String::from_utf16(&short[..end]).unwrap(), "🚓xyz");

        let mut too_short = [0xFFFF; 2];
        write_infottip("🚓", &mut too_short);
        assert_eq!(too_short[0], 0, "an emoji is not split when the UTF-16 buffer is too small");
        assert_eq!(too_short[1], 0xFFFF, "the helper does not touch unused buffer space");
    }

    #[test]
    fn setting_ids_map_back_to_rows() {
        assert_eq!(setting_row_of(ID_SETTING_BASE), Some((0, 0)));
        assert_eq!(setting_row_of(ID_SETTING_BASE + 1), Some((0, 1)));
        assert_eq!(setting_row_of(ID_SETTING_BASE + 2), Some((0, 2)));
        assert_eq!(setting_row_of(ID_SETTING_BASE + 3), Some((0, 3)));
        assert_eq!(setting_row_of(ID_SETTING_BASE + 4), Some((1, 0)));
        assert_eq!(setting_row_of(ID_SETTING_BASE - 1), None);
        assert_eq!(setting_row_of(ID_SETTING_BASE + crate::layout::SETTING_ROWS as i32 * 4), None);
        assert_eq!(setting_row_of(ID_PLAY), None);
    }

    #[test]
    fn the_controls_of_a_row_do_not_collide_with_other_controls() {
        // The layout test covers the geometry; this checks the id space does not run into the buttons.
        let last = ID_SETTING_BASE + crate::layout::SETTING_ROWS as i32 * 4 - 1;
        assert!(last < ID_SETTING_BASE + 32);
        assert!(setting_row_of(last).is_some());
    }
}
