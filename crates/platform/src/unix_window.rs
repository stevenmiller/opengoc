// SPDX-License-Identifier: GPL-3.0-or-later
//! Winit + softbuffer window backend. Coordinates and frame scaling use the shared display module.
use crate::display::{self, ButtonGate, Presenter, Settings};
use std::cell::{Cell, RefCell};
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Event as WinitEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop, EventLoopBuilder};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::platform::pump_events::EventLoopExtPumpEvents;
#[cfg(not(target_os = "macos"))]
use winit::platform::x11::EventLoopBuilderExtX11;
#[cfg(target_os = "macos")]
use winit::platform::macos::EventLoopBuilderExtMacOS;
use winit::window::{Fullscreen, WindowBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Key(u32), Click(i32, i32, bool), Mouse(i32, i32, u8), Release(i32, i32, bool),
    Middle(i32, i32, bool), Move(i32, i32), Char(u32), Wheel(i32, i32, i32),
    Resized(u32, u32), Focus(bool), CloseRequested, Closed,
}

thread_local! {
    static LOOP: RefCell<Option<EventLoop<()>>> = const { RefCell::new(None) };
    static SETTINGS: Cell<Settings> = Cell::new(Settings::default());
    #[cfg(target_os = "macos")]
    static DISPLAY_KEY: Cell<Option<&'static str>> = const { Cell::new(None) };
    /// The keys down now, by virtual-key code (the game polls Ctrl, Space and others, as `GetKeyState`).
    static HELD: RefCell<[bool; 256]> = const { RefCell::new([false; 256]) };
}

/// Whether virtual key `vk` is down, as of the events read so far.
pub fn key_held(vk: u32) -> bool {
    HELD.with(|h| h.borrow().get(vk as usize).copied().unwrap_or(false))
}

/// The X11 libraries the window loads at run time, with their Ubuntu/Debian package. winit opens them itself and
/// panics without a readable message when an xkbcommon one is missing (seen on a minimal Ubuntu 24.04 image), so the
/// window checks them first.
#[cfg(not(target_os = "macos"))]
const WINDOW_LIBRARIES: &[(&str, &str)] = &[
    ("libX11.so.6", "libx11-6"),
    ("libxkbcommon.so.0", "libxkbcommon0"),
    ("libxkbcommon-x11.so.0", "libxkbcommon-x11-0"),
];

#[cfg(not(target_os = "macos"))]
#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(name: *const std::ffi::c_char, flags: std::ffi::c_int) -> *mut std::ffi::c_void;
    fn dlclose(handle: *mut std::ffi::c_void) -> std::ffi::c_int;
}

#[cfg(not(target_os = "macos"))]
fn library_present(name: &str) -> bool {
    let Ok(name) = std::ffi::CString::new(name) else { return false };
    // SAFETY: a NUL-terminated name; RTLD_LAZY (1). The handle is closed again at once.
    let handle = unsafe { dlopen(name.as_ptr(), 1) };
    if handle.is_null() {
        return false;
    }
    unsafe { dlclose(handle) };
    true
}

/// The message for the window libraries `present` does not find, or `None` when all are there.
#[cfg(not(target_os = "macos"))]
fn missing_window_libraries(present: impl Fn(&str) -> bool) -> Option<String> {
    let missing: Vec<_> = WINDOW_LIBRARIES.iter().filter(|(lib, _)| !present(lib)).collect();
    if missing.is_empty() {
        return None;
    }
    let libs: Vec<_> = missing.iter().map(|(lib, _)| *lib).collect();
    let packages: Vec<_> = missing.iter().map(|(_, package)| *package).collect();
    Some(format!("cannot open the game window: missing system libraries {}. On Ubuntu or Debian install them with: \
        sudo apt install {}", libs.join(", "), packages.join(" ")))
}

pub struct TimerResolution;
impl TimerResolution { pub fn new() -> Self { Self } }

struct State {
    window: Arc<winit::window::Window>,
    _context: softbuffer::Context<Arc<winit::window::Window>>,
    surface: softbuffer::Surface<Arc<winit::window::Window>, Arc<winit::window::Window>>,
    events: Vec<Event>,
    frame: Vec<u32>,
    /// The sharp text drawn over the scaled frame.
    text: Option<crate::sharptext::Overlay>,
    frame_w: u32,
    frame_h: u32,
    view: Option<(i32, i32, i32, i32)>,
    settings: Settings,
    presenter: Presenter,
    mouse: (i32, i32),
    buttons: u8,
    gate: ButtonGate,
    wheel: bool,
    ask_close: bool,
    open: bool,
    focused: bool,
    mods: ModifiersState,
}

pub struct Window { state: Rc<RefCell<State>> }

impl Window {
    pub fn create(title: &str, frame_w: u32, frame_h: u32, scale: u32, fullscreen: bool) -> Result<Self, String> {
        let settings = display_settings();
        let scale = scale.max(1);
        Self::create_inner(title, frame_w, frame_h, frame_w.saturating_mul(scale), frame_h.saturating_mul(scale), fullscreen, settings)
    }

    pub fn create_ui(title: &str, frame_w: u32, frame_h: u32, ui: u32, fullscreen: bool) -> Result<Self, String> {
        let ui = ui.max(1);
        Self::create_inner(title, frame_w, frame_h, frame_w.saturating_mul(ui), frame_h.saturating_mul(ui), fullscreen, display_settings())
    }

    fn create_inner(title: &str, frame_w: u32, frame_h: u32, client_w: u32, client_h: u32, fullscreen: bool, settings: Settings) -> Result<Self, String> {
        LOOP.with(|cell| {
            if cell.borrow().is_none() {
                #[cfg(not(target_os = "macos"))]
                if let Some(message) = missing_window_libraries(library_present) {
                    return Err(message);
                }
                let mut builder = EventLoopBuilder::<()>::with_user_event();
                #[cfg(not(target_os = "macos"))]
                builder.with_x11();
                // Handle Cmd+Q through the same confirmation as a window close, not immediate termination.
                #[cfg(target_os = "macos")]
                builder.with_default_menu(false);
                let event_loop = builder.build().map_err(|e| format!("event loop: {e}"))?;
                *cell.borrow_mut() = Some(event_loop);
            }
            let event_loop = cell.borrow();
            let target = event_loop.as_ref().ok_or("event loop unavailable")?;
            let window = Arc::new(WindowBuilder::new().with_title(title.to_owned())
                .with_inner_size(LogicalSize::new(client_w.max(1), client_h.max(1)))
                .with_resizable(true).build(target).map_err(|e| format!("create window: {e}"))?);
            // a 1x request opens at 2x when the monitor has room: 640x480 is tiny on a modern screen
            if client_w == frame_w && client_h == frame_h {
                if let Some(monitor) = window.current_monitor().or_else(|| window.primary_monitor()) {
                    let reported = monitor.size();
                    let m = sane_monitor_size(reported.width, reported.height);
                    // Size the initial window in points on macOS. The presenter, mouse
                    // and resize events all stay in physical pixels, including after a move.
                    #[cfg(target_os = "macos")]
                    let dpi = initial_dpi(window.scale_factor());
                    #[cfg(not(target_os = "macos"))]
                    let dpi = 192;
                    let (w, h) = display::initial_client(frame_w as i32, frame_h as i32, dpi,
                        (m.0 * 9 / 10) as i32, (m.1 * 9 / 10) as i32, settings.mode);
                    let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(w as u32, h as u32));
                }
            }
            if fullscreen || settings.fullscreen { window.set_fullscreen(Some(Fullscreen::Borderless(None))); }
            let context = softbuffer::Context::new(window.clone()).map_err(|e| format!("create software context: {e}"))?;
            let surface = softbuffer::Surface::new(&context, window.clone()).map_err(|e| format!("create software surface: {e}"))?;
            let state = State {
                window, _context: context, surface, events: Vec::new(), frame: vec![0; (frame_w as usize).saturating_mul(frame_h as usize)], text: None,
                frame_w, frame_h, view: None, settings, presenter: Presenter::default(), mouse: (0, 0), buttons: 0,
                gate: ButtonGate::default(), wheel: false, ask_close: false, open: true, focused: true,
                mods: ModifiersState::empty(),
            };
            Ok(Self { state: Rc::new(RefCell::new(state)) })
        })
    }

    pub fn is_open(&self) -> bool { self.state.borrow().open }
    pub fn set_title(&self, title: &str) { self.state.borrow().window.set_title(title); }
    pub fn present(&self, bgra: Vec<u32>, w: u32, h: u32) { self.state.borrow_mut().present(&bgra, w, h, None); }
    pub fn present_px(&self, px: &[u32], w: u32, h: u32) -> bool { self.state.borrow_mut().present(px, w, h, None) }
    pub fn present_text(&self, px: &[u32], w: u32, h: u32, text: Option<crate::sharptext::Overlay>) -> bool { self.state.borrow_mut().present(px, w, h, text) }
    /// How many times larger than itself the window shows a whole `w`x`h` frame now.
    pub fn enlargement(&self, w: u32, h: u32) -> f64 {
        let state = self.state.borrow();
        let size = state.window.inner_size();
        display::enlargement(size.width as i32, size.height as i32, w as i32, h as i32, state.settings.mode)
    }
    /// The Unix presenter crops first, then applies the regular layout to the view.
    pub fn screenshot_png(&self) -> Option<Vec<u8>> {
        let state = self.state.borrow();
        let size = state.window.inner_size();
        let (w, h) = (size.width as usize, size.height as usize);
        if w == 0 || h == 0 { return None; }
        let (x, y, vw, vh) = state.current_view(state.frame_w as i32, state.frame_h as i32);
        let src: Vec<_> = (y..y + vh).flat_map(|row| {
            let i = row as usize * state.frame_w as usize + x as usize;
            state.frame[i..i + vw as usize].iter().copied()
        }).collect();
        let px = display::shown_text(&src, vw as usize, vh as usize, w, h, &state.settings, false, (x, y), state.text.as_ref());
        Some(crate::png::encode(&px, w, h))
    }
    pub fn set_view(&self, view: Option<(i32, i32, i32, i32)>) { self.state.borrow_mut().view = view; }
    pub fn set_frame_size(&self, w: u32, h: u32) {
        let mut state = self.state.borrow_mut();
        state.frame_w = w.max(1); state.frame_h = h.max(1);
        let len = (state.frame_w as usize).saturating_mul(state.frame_h as usize);
        state.frame.resize(len, 0);
    }
    pub fn trace_transition(&self, _name: &str) {}
    pub fn to_frame(&self, x: i32, y: i32) -> (i32, i32) { self.state.borrow().to_frame(x, y) }
    /// Frame coordinates → the first client pixel that shows them (the game's `--drive` test aid).
    pub fn frame_to_client(&self, fx: i32, fy: i32) -> (i32, i32) {
        let (layout, ox, oy, vw, vh) = self.state.borrow().client_layout();
        display::frame_to_client(layout, vw, vh, fx - ox, fy - oy)
    }
    /// Events for the next [`Window::poll_events`] to return (the game's `--drive` test aid).
    pub fn inject(&self, events: impl IntoIterator<Item = Event>) { self.state.borrow_mut().events.extend(events); }
    pub fn cursor_frame_pos(&self) -> Option<(i32, i32)> { Some(self.state.borrow().to_frame(self.state.borrow().mouse.0, self.state.borrow().mouse.1)) }
    pub fn enable_wheel(&self) { self.state.borrow_mut().wheel = true; }
    pub fn ask_before_close(&self) { self.state.borrow_mut().ask_close = true; }
    pub fn set_system_cursor(&self, on: bool) { self.state.borrow().window.set_cursor_visible(on); }
    pub fn poll_events(&self, wait: bool) -> Vec<Event> {
        let state = self.state.clone();
        LOOP.with(|cell| {
            let mut loop_ref = cell.borrow_mut();
            if let Some(event_loop) = loop_ref.as_mut() {
                let timeout = if wait { Some(Duration::from_millis(15)) } else { Some(Duration::ZERO) };
                let _ = event_loop.pump_events(timeout, |event, target| {
                    target.set_control_flow(ControlFlow::Poll);
                    if let WinitEvent::WindowEvent { window_id, event } = event {
                        let mut s = state.borrow_mut();
                        if window_id == s.window.id() { s.handle(event); }
                    }
                });
            }
        });
        std::mem::take(&mut self.state.borrow_mut().events)
    }
    pub fn close(&self) { self.state.borrow_mut().open = false; self.state.borrow().window.set_visible(false); }
}

impl State {
    fn current_view(&self, fw: i32, fh: i32) -> (i32, i32, i32, i32) {
        self.view.map(|(x, y, w, h)| (x.max(0).min(fw), y.max(0).min(fh), w.max(1).min(fw), h.max(1).min(fh))).unwrap_or((0, 0, fw, fh))
    }
    fn client_layout(&self) -> (display::Layout, i32, i32, i32, i32) {
        let size = self.window.inner_size();
        let (fw, fh) = (self.frame_w as i32, self.frame_h as i32);
        let (ox, oy, vw, vh) = self.current_view(fw, fh);
        (display::layout(size.width as i32, size.height as i32, vw, vh, self.settings.mode), ox, oy, vw, vh)
    }
    fn to_frame(&self, x: i32, y: i32) -> (i32, i32) {
        let (layout, ox, oy, vw, vh) = self.client_layout();
        let (x, y) = display::to_frame(layout, vw, vh, x, y);
        (x + ox, y + oy)
    }
    fn present(&mut self, pixels: &[u32], w: u32, h: u32, text: Option<crate::sharptext::Overlay>) -> bool {
        if w == 0 || h == 0 { return false; }
        let needed = w as usize * h as usize;
        if pixels.len() < needed { return false; }
        self.frame_w = w; self.frame_h = h;
        self.frame.clear(); self.frame.extend_from_slice(&pixels[..needed]);
        self.text = text;
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 { return false; }
        let (ox, oy, vw, vh) = self.current_view(w as i32, h as i32);
        let layout = display::layout(size.width as i32, size.height as i32, vw, vh, self.settings.mode);
        let frame = &self.frame;
        let src: Vec<u32> = (oy..oy + vh).flat_map(|y| {
            let start = y as usize * w as usize + ox as usize;
            frame[start..start + vw as usize].iter().copied()
        }).collect();
        let sampling = self.settings.sampling();
        let mut scaled = self.presenter.present(&src, vw as usize, vh as usize, layout.w as usize, layout.h as usize, sampling).to_vec();
        if let Some(t) = &self.text { t.paint(&mut scaled, layout.w, layout.h, (ox, oy, vw, vh)); }
        if self.surface.resize(NonZeroU32::new(size.width).unwrap(), NonZeroU32::new(size.height).unwrap()).is_err() { return false; }
        let Ok(mut buffer) = self.surface.buffer_mut() else { return false; };
        buffer.fill(0);
        for row in 0..layout.h as usize {
            let dst = (layout.y as usize + row) * size.width as usize + layout.x as usize;
            let src = row * layout.w as usize;
            for (out, &p) in buffer[dst..dst + layout.w as usize].iter_mut().zip(&scaled[src..src + layout.w as usize]) {
                *out = p & 0x00ff_ffff;
            }
        }
        buffer.present().is_ok()
    }
    fn handle(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.request_close(),
            WindowEvent::Resized(size) => self.events.push(Event::Resized(size.width, size.height)),
            WindowEvent::Focused(on) => { if !on { HELD.with(|h| h.borrow_mut().fill(false)); } if self.focused != on { self.focused = on; self.events.push(Event::Focus(on)); } }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x as i32, position.y as i32);
                self.events.push(Event::Mouse(self.mouse.0, self.mouse.1, self.gate.held(self.buttons)));
                self.events.push(Event::Move(self.mouse.0, self.mouse.1));
            }
            WindowEvent::MouseInput { state, button, .. } => self.mouse_button(state, button),
            WindowEvent::MouseWheel { delta, .. } if self.wheel => {
                let d = match delta { MouseScrollDelta::LineDelta(_, y) => (y * 120.0) as i32, MouseScrollDelta::PixelDelta(p) => (p.y / 3.0) as i32 };
                self.events.push(Event::Wheel(self.mouse.0, self.mouse.1, d));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                #[cfg(target_os = "macos")]
                if event.state == ElementState::Pressed && self.mods.super_key() {
                    if let Some(action) = command_key(&event.logical_key) {
                        if !event.repeat {
                            match action {
                                Event::CloseRequested => self.request_close(),
                                other => self.events.push(other),
                            }
                        }
                        return;
                    }
                }
                let code = physical_key(event.physical_key);
                if code != 0 {
                    HELD.with(|h| if let Some(k) = h.borrow_mut().get_mut(code as usize) { *k = event.state == ElementState::Pressed });
                }
                if event.state == ElementState::Pressed {
                    let mut mods = 0;
                    if self.mods.control_key() { mods |= crate::KEY_CTRL; }
                    if self.mods.shift_key() { mods |= crate::KEY_SHIFT; }
                    if self.mods.alt_key() { mods |= crate::KEY_ALT; }
                    if event.repeat { mods |= crate::KEY_REPEAT; }
                    self.special_key(code, mods);
                    if code != 0 { self.events.push(Event::Key(code | mods)); }
                    if let Some(text) = event.text { for c in text.chars() { self.events.push(Event::Char(c as u32)); } }
                }
            }
            WindowEvent::RedrawRequested => {}
            _ => {}
        }
    }
    fn request_close(&mut self) {
        if self.ask_close { self.events.push(Event::CloseRequested); }
        else { self.open = false; self.events.push(Event::Closed); }
    }
    fn mouse_button(&mut self, state: ElementState, button: MouseButton) {
        let (bit, right, middle) = match button { MouseButton::Left => (1, false, false), MouseButton::Right => (2, true, false), MouseButton::Middle => (4, false, true), _ => return };
        match state {
            ElementState::Pressed => {
                self.buttons |= bit;
                if middle { self.events.push(Event::Middle(self.mouse.0, self.mouse.1, true)); return; }
                let inside = { let (l, _, _, _, _) = self.client_layout(); display::inside(l, self.mouse.0, self.mouse.1) };
                if self.gate.press(bit, inside) {
                    self.events.push(Event::Mouse(self.mouse.0, self.mouse.1, self.buttons));
                    self.events.push(Event::Click(self.mouse.0, self.mouse.1, right));
                }
            }
            ElementState::Released => {
                self.buttons &= !bit;
                if middle { self.events.push(Event::Middle(self.mouse.0, self.mouse.1, false)); return; }
                if self.gate.release(bit) {
                    self.events.push(Event::Mouse(self.mouse.0, self.mouse.1, self.buttons));
                    if !right { self.events.push(Event::Release(self.mouse.0, self.mouse.1, self.mods.shift_key())); }
                }
            }
        }
    }
    fn special_key(&mut self, key: u32, mods: u32) {
        if key == 0x7a && mods & crate::KEY_CTRL != 0 {
            self.settings.mode = self.settings.mode.next();
            set_display_settings(self.settings);
        } else if key == 0x7a && mods & crate::KEY_SHIFT != 0 {
            self.settings.next_sampling();
            set_display_settings(self.settings);
        } else if key == 0x7a || (key == 0x0d && mods & crate::KEY_ALT != 0) {
            let current = self.window.fullscreen().is_some();
            self.window.set_fullscreen(if current { None } else { Some(Fullscreen::Borderless(None)) });
            self.settings.fullscreen = !current;
            set_display_settings(self.settings);
        } else {
            return;
        }
        #[cfg(target_os = "macos")]
        DISPLAY_KEY.with(|key| {
            if let Some(key) = key.get() {
                crate::registry::write_dwords(key, &self.settings.values());
            }
        });
    }
}

#[cfg(target_os = "macos")]
fn initial_dpi(scale: f64) -> u32 {
    (192.0 * scale).round() as u32
}

// The menu consumes WM_CHAR-style control characters, not the raw letter.
#[cfg(target_os = "macos")]
fn command_key(key: &winit::keyboard::Key) -> Option<Event> {
    let winit::keyboard::Key::Character(c) = key else { return None };
    match c.as_str() {
        "q" | "Q" => Some(Event::CloseRequested),
        "c" | "C" => Some(Event::Char(3)),
        "v" | "V" => Some(Event::Char(22)),
        _ => None,
    }
}

#[cfg(all(test, target_os = "macos"))]
mod mac_tests {
    use super::*;
    #[test]
    fn command_keys_are_not_typed_as_letters() {
        use winit::keyboard::Key;
        let action = |s: &str| command_key(&Key::Character(s.into()));
        assert_eq!(action("Q"), Some(Event::CloseRequested));
        assert_eq!(action("c"), Some(Event::Char(3)));
        assert_eq!(action("v"), Some(Event::Char(22)));
        assert_eq!(action("a"), None);
    }
    #[test]
    fn retina_keeps_the_same_point_size_when_there_is_room() {
        for scale in [1, 2] {
            let size = display::initial_client(640, 480, initial_dpi(scale as f64),
                1600 * scale, 1000 * scale, display::ScaleMode::Fit);
            assert_eq!(size, (1280 * scale, 960 * scale));
        }
    }
}

fn physical_key(key: PhysicalKey) -> u32 {
    let PhysicalKey::Code(k) = key else { return 0; };
    match k {
        KeyCode::Escape => 0x1b, KeyCode::Enter | KeyCode::NumpadEnter => 0x0d, KeyCode::Tab => 0x09, KeyCode::Backspace => 0x08,
        KeyCode::ArrowLeft => 0x25, KeyCode::ArrowUp => 0x26, KeyCode::ArrowRight => 0x27, KeyCode::ArrowDown => 0x28,
        KeyCode::Home => 0x24, KeyCode::End => 0x23, KeyCode::PageUp => 0x21, KeyCode::PageDown => 0x22,
        KeyCode::Insert => 0x2d, KeyCode::Delete => 0x2e, KeyCode::Space => 0x20,
        KeyCode::F1 => 0x70, KeyCode::F2 => 0x71, KeyCode::F3 => 0x72, KeyCode::F4 => 0x73, KeyCode::F5 => 0x74, KeyCode::F6 => 0x75,
        KeyCode::F7 => 0x76, KeyCode::F8 => 0x77, KeyCode::F9 => 0x78, KeyCode::F10 => 0x79, KeyCode::F11 => 0x7a, KeyCode::F12 => 0x7b,
        KeyCode::KeyA => b'A' as u32, KeyCode::KeyB => b'B' as u32, KeyCode::KeyC => b'C' as u32, KeyCode::KeyD => b'D' as u32,
        KeyCode::KeyE => b'E' as u32, KeyCode::KeyF => b'F' as u32, KeyCode::KeyG => b'G' as u32, KeyCode::KeyH => b'H' as u32,
        KeyCode::KeyI => b'I' as u32, KeyCode::KeyJ => b'J' as u32, KeyCode::KeyK => b'K' as u32, KeyCode::KeyL => b'L' as u32,
        KeyCode::KeyM => b'M' as u32, KeyCode::KeyN => b'N' as u32, KeyCode::KeyO => b'O' as u32, KeyCode::KeyP => b'P' as u32,
        KeyCode::KeyQ => b'Q' as u32, KeyCode::KeyR => b'R' as u32, KeyCode::KeyS => b'S' as u32, KeyCode::KeyT => b'T' as u32,
        KeyCode::KeyU => b'U' as u32, KeyCode::KeyV => b'V' as u32, KeyCode::KeyW => b'W' as u32, KeyCode::KeyX => b'X' as u32,
        KeyCode::KeyY => b'Y' as u32, KeyCode::KeyZ => b'Z' as u32,
        KeyCode::Digit0 => b'0' as u32, KeyCode::Digit1 => b'1' as u32, KeyCode::Digit2 => b'2' as u32, KeyCode::Digit3 => b'3' as u32,
        KeyCode::Digit4 => b'4' as u32, KeyCode::Digit5 => b'5' as u32, KeyCode::Digit6 => b'6' as u32, KeyCode::Digit7 => b'7' as u32,
        KeyCode::Digit8 => b'8' as u32, KeyCode::Digit9 => b'9' as u32,
        // punctuation by position, as the Windows backend reports it (`crate::key_by_position`)
        KeyCode::Semicolon => 0xba, KeyCode::Equal => 0xbb, KeyCode::Comma => 0xbc, KeyCode::Minus => 0xbd,
        KeyCode::Period => 0xbe, KeyCode::Slash => 0xbf, KeyCode::Backquote => 0xc0, KeyCode::BracketLeft => 0xdb,
        KeyCode::Backslash => 0xdc, KeyCode::BracketRight => 0xdd, KeyCode::Quote => 0xde,
        KeyCode::Numpad0 => 0x60, KeyCode::Numpad1 => 0x61, KeyCode::Numpad2 => 0x62, KeyCode::Numpad3 => 0x63,
        KeyCode::Numpad4 => 0x64, KeyCode::Numpad5 => 0x65, KeyCode::Numpad6 => 0x66, KeyCode::Numpad7 => 0x67,
        KeyCode::Numpad8 => 0x68, KeyCode::Numpad9 => 0x69, KeyCode::NumpadMultiply => 0x6a, KeyCode::NumpadAdd => 0x6b,
        KeyCode::NumpadSubtract => 0x6d, KeyCode::NumpadDecimal => 0x6e, KeyCode::NumpadDivide => 0x6f,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => 0x10, KeyCode::ControlLeft | KeyCode::ControlRight => 0x11,
        KeyCode::AltLeft | KeyCode::AltRight => 0x12,
        _ => 0,
    }
}

/// Ignore invalid compositor monitor sizes rather than feeding them to the initial window scale calculation.
fn sane_monitor_size(width: u32, height: u32) -> (u32, u32) {
    const MIN_WIDTH: u32 = 320;
    const MIN_HEIGHT: u32 = 200;
    const MAX: u32 = 16_384;
    if !(MIN_WIDTH..=MAX).contains(&width) || !(MIN_HEIGHT..=MAX).contains(&height) {
        (640, 480)
    } else {
        (width, height)
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod window_library_tests {
    use super::{library_present, missing_window_libraries};

    #[test]
    fn names_each_missing_library_and_its_package() {
        assert_eq!(missing_window_libraries(|_| true), None);
        let message = missing_window_libraries(|lib| lib != "libxkbcommon-x11.so.0").unwrap();
        assert!(message.contains("libxkbcommon-x11.so.0") && message.ends_with("sudo apt install libxkbcommon-x11-0"));
        assert!(!message.contains("libX11.so.6"));
        assert!(missing_window_libraries(|_| false).unwrap().ends_with("libx11-6 libxkbcommon0 libxkbcommon-x11-0"));
    }

    #[test]
    fn probes_real_libraries() {
        assert!(library_present("libc.so.6"));
        assert!(!library_present("libopengoc-no-such-library.so.0"));
    }
}

#[cfg(test)]
mod monitor_size_tests {
    use super::sane_monitor_size;

    #[test]
    fn rejects_absurd_monitor_sizes_and_keeps_normal_sizes() {
        assert_eq!(sane_monitor_size(1280, 800), (1280, 800));
        assert_eq!(sane_monitor_size(131_072, 1), (640, 480));
        assert_eq!(sane_monitor_size(16_385, 768), (640, 480));
        assert_eq!(sane_monitor_size(319, 600), (640, 480));
        assert_eq!(sane_monitor_size(640, 199), (640, 480));
        assert_eq!(sane_monitor_size(640, 200), (640, 200));
    }
}

pub fn message_box(title: &str, message: &str) { eprintln!("{title}: {message}"); }
pub fn desktop_size() -> Option<(i32, i32, u32)> { None }
pub fn display_settings() -> Settings { SETTINGS.with(Cell::get) }
pub fn set_display_settings(s: Settings) { SETTINGS.with(|c| c.set(s)); }
pub fn init_display(key: &'static str, args: &[String]) -> Settings {
    // Linux has no launcher: start fullscreen unless --windowed asks otherwise (F11 / Alt+Enter toggles)
    let s = Settings::from_stored(|name| crate::registry::read_dword(key, name));
    #[cfg(not(target_os = "macos"))]
    let s = Settings { fullscreen: true, ..s };
    #[cfg(target_os = "macos")]
    DISPLAY_KEY.with(|k| k.set(Some(key)));
    let s = s.with_args(args);
    set_display_settings(s);
    s
}
pub fn tick_count() -> u32 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u32 }
/// The date and time (UTC here: no time-zone database is linked): (year, month, day, hour, minute, second).
pub fn local_time() -> (u32, u32, u32, u32, u32, u32) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    let (days, rem) = ((secs / 86_400) as i64, (secs % 86_400) as u32);
    // civil-from-days (proleptic Gregorian)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as u32;
    (y, m, d, rem / 3600, rem / 60 % 60, rem % 60)
}
pub fn sleep_ms(ms: u32) { std::thread::sleep(Duration::from_millis(ms as u64)); }
