// SPDX-License-Identifier: GPL-3.0-or-later
//! The scripted input of `editor --keys "<script>"`: platform events (`platform::win32::Event`) as the window procedure
//! reports them, fed through the window's own handler (`App::event`) without a window, so tests drive the live key
//! and mouse code. Window pixels are frame pixels (`Headless`).
//!
//! A script is steps separated by spaces; each step is one batch of events (one poll of the window loop), then one
//! frame is drawn:
//!
//! - a key, with modifiers: `N`, `Shift+X`, `Ctrl+Shift+M`, `Alt+X`, `Esc`, `Enter`, `Tab`, `Space`, `Backspace`,
//!   `Home`, `Left` / `Right` / `Up` / `Down`, `PgUp` / `PgDn`, `Plus` / `Minus`, `F1`..`F12`, a letter or digit;
//!   `*n` repeats it n times in the same batch (`Backspace*80`). As in the window: the held modifiers' own key
//!   downs come first (`Key(0x10 | KEY_SHIFT)` ...), then the key (`Key(vk | modifiers)`), then the `WM_CHAR` that
//!   `TranslateMessage` makes of it (a letter, its control code with Ctrl, `0x0D` for Enter ...; none with Alt).
//! - `"text"`: types the text (per character its key down and its `WM_CHAR`), spaces allowed, no `"` inside.
//! - `move:X,Y` / `click:X,Y` / `rclick:X,Y`: the mouse to window pixel X,Y (`Mouse` + `Move`), a left / right
//!   press and release there (`Mouse` + `Click`, `Mouse` + `Release`).
//! - `tile:X,Y` / `pin:X,Y` / `rpin:X,Y`: the same at the centre of map tile X,Y as the plan shows it now (refused
//!   when the tile is not on the screen).
//! - `rdrag:X,Y,X2,Y2`: a right-button drag (pans the plan).
//! - `wheel:X,Y,D`: the wheel turned by D (120 a notch) with the pointer at X,Y.
//! - `close`: the window's close box / Alt+F4 (`CloseRequested`).

#![cfg(windows)]

use platform::win32::Event;
use platform::{KEY_ALT, KEY_CTRL, KEY_SHIFT};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A key: virtual-key code, modifiers (`KEY_*`), repeat count.
    Key(u32, u32, u32),
    Text(String),
    Move(i32, i32),
    Click(i32, i32, bool),
    Tile(i32, i32),
    Pin(i32, i32, bool),
    RDrag(i32, i32, i32, i32),
    Wheel(i32, i32, i32),
    Close,
}

fn key_code(name: &str) -> Option<u32> {
    let n = name.to_ascii_lowercase();
    Some(match n.as_str() {
        "esc" | "escape" => 0x1B,
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "space" => 0x20,
        "backspace" | "bs" => 0x08,
        "home" => 0x24,
        "end" => 0x23,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "pgup" => 0x21,
        "pgdn" => 0x22,
        "del" | "delete" => 0x2E,
        "plus" => 0xBB,
        "minus" => 0xBD,
        _ if n.len() == 1 && n.as_bytes()[0].is_ascii_alphanumeric() => n.as_bytes()[0].to_ascii_uppercase() as u32,
        _ if n.starts_with('f') && n.len() <= 3 => {
            let i: u32 = n[1..].parse().ok()?;
            if !(1..=12).contains(&i) {
                return None;
            }
            0x6F + i
        }
        _ => return None,
    })
}

fn ints(s: &str, n: usize) -> Result<Vec<i32>, String> {
    let v: Vec<i32> = s.split(',').map(|p| p.trim().parse::<i32>()).collect::<Result<_, _>>().map_err(|_| format!("{s}: expected {n} numbers"))?;
    if v.len() != n {
        return Err(format!("{s}: expected {n} numbers"));
    }
    Ok(v)
}

/// Splits the script into steps.
pub fn parse(script: &str) -> Result<Vec<Step>, String> {
    let mut out = Vec::new();
    let mut rest = script.trim_start();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('"') {
            let end = r.find('"').ok_or("a \"text\" step without its closing quote")?;
            out.push(Step::Text(r[..end].to_string()));
            rest = r[end + 1..].trim_start();
            continue;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let tok = &rest[..end];
        rest = rest[end..].trim_start();
        if let Some((kind, a)) = tok.split_once(':') {
            out.push(match kind.to_ascii_lowercase().as_str() {
                "move" => ints(a, 2).map(|v| Step::Move(v[0], v[1]))?,
                "click" => ints(a, 2).map(|v| Step::Click(v[0], v[1], false))?,
                "rclick" => ints(a, 2).map(|v| Step::Click(v[0], v[1], true))?,
                "tile" => ints(a, 2).map(|v| Step::Tile(v[0], v[1]))?,
                "pin" => ints(a, 2).map(|v| Step::Pin(v[0], v[1], false))?,
                "rpin" => ints(a, 2).map(|v| Step::Pin(v[0], v[1], true))?,
                "rdrag" => ints(a, 4).map(|v| Step::RDrag(v[0], v[1], v[2], v[3]))?,
                "wheel" => ints(a, 3).map(|v| Step::Wheel(v[0], v[1], v[2]))?,
                _ => return Err(format!("{tok}: unknown step")),
            });
            continue;
        }
        if tok.eq_ignore_ascii_case("close") {
            out.push(Step::Close);
            continue;
        }
        let (tok, times) = match tok.rsplit_once('*') {
            Some((k, n)) => (k, n.parse::<u32>().map_err(|_| format!("{tok}: bad repeat count"))?),
            None => (tok, 1),
        };
        let mut mods = 0;
        let parts: Vec<&str> = tok.split('+').collect();
        // `Plus` names the + key; a lone `+` too
        let (mod_parts, key) = if tok == "+" { (&parts[..0], "plus") } else { (&parts[..parts.len() - 1], parts[parts.len() - 1]) };
        for m in mod_parts {
            mods |= match m.to_ascii_lowercase().as_str() {
                "ctrl" => KEY_CTRL,
                "shift" => KEY_SHIFT,
                "alt" => KEY_ALT,
                _ => return Err(format!("{tok}: unknown modifier {m}")),
            };
        }
        let vk = key_code(key).ok_or_else(|| format!("{tok}: unknown key"))?;
        out.push(Step::Key(vk, mods, times));
    }
    Ok(out)
}

/// The `WM_CHAR` that `TranslateMessage` makes of a key down (US layout), if any.
fn char_of(vk: u32, mods: u32) -> Option<u32> {
    if mods & KEY_ALT != 0 {
        return None; // WM_SYSCHAR: the window procedure drops it
    }
    let shift = mods & KEY_SHIFT != 0;
    let ctrl = mods & KEY_CTRL != 0;
    match vk {
        0x41..=0x5A if ctrl => Some(vk - 0x40),
        0x41..=0x5A => Some(if shift { vk } else { vk + 0x20 }),
        0x30..=0x39 if !ctrl && !shift => Some(vk),
        0x30..=0x39 if !ctrl => Some(b")!@#$%^&*("[(vk - 0x30) as usize] as u32),
        0x20 => Some(0x20),
        0x0D => Some(if ctrl { 0x0A } else { 0x0D }),
        0x1B | 0x09 if !ctrl => Some(vk),
        0x08 => Some(if ctrl { 0x7F } else { 0x08 }),
        0xBB if !ctrl => Some(if shift { '+' as u32 } else { '=' as u32 }),
        0xBD if !ctrl => Some(if shift { '_' as u32 } else { '-' as u32 }),
        _ => None,
    }
}

/// The key down of a typed character (US layout), with Shift for the shifted ones.
fn key_of_char(c: char) -> (u32, u32) {
    match c {
        'a'..='z' => (c.to_ascii_uppercase() as u32, 0),
        'A'..='Z' => (c as u32, KEY_SHIFT),
        '0'..='9' | ' ' => (c as u32, 0),
        '-' => (0xBD, 0),
        '_' => (0xBD, KEY_SHIFT),
        '.' => (0xBE, 0),
        ',' => (0xBC, 0),
        '/' => (0xBF, 0),
        '\\' => (0xDC, 0),
        ':' => (0xBA, KEY_SHIFT),
        ';' => (0xBA, 0),
        _ => (0, 0),
    }
}

fn key_events(out: &mut Vec<Event>, vk: u32, mods: u32) {
    // the held modifiers' own key downs (WM_KEYDOWN VK_CONTROL / VK_SHIFT report the modifiers already held)
    let mut held = 0;
    for (m, code) in [(KEY_CTRL, 0x11), (KEY_SHIFT, 0x10)] {
        if mods & m != 0 {
            held |= m;
            out.push(Event::Key(code | held));
        }
    }
    if mods & KEY_ALT != 0 && !(0x41..=0x5A).contains(&vk) {
        return; // Alt + a non-letter: WM_SYSKEYDOWN, not reported (Alt+Enter, F10 aside)
    }
    out.push(Event::Key(vk | mods));
    if let Some(c) = char_of(vk, mods) {
        out.push(Event::Char(c));
    }
}

fn press(out: &mut Vec<Event>, x: i32, y: i32, right: bool) {
    out.push(Event::Mouse(x, y, 0));
    out.push(Event::Move(x, y));
    out.push(Event::Mouse(x, y, if right { 2 } else { 1 }));
    out.push(Event::Click(x, y, right));
    out.push(Event::Mouse(x, y, 0));
    if !right {
        out.push(Event::Release(x, y, false));
    }
}

/// The events of one step. `ed` gives the screen position of a map tile (`tile:` / `pin:`).
pub fn events(step: &Step, ed: Option<&crate::Editor>) -> Result<Vec<Event>, String> {
    let mut out = Vec::new();
    let at = |x: i32, y: i32| -> Result<(i32, i32), String> {
        let ed = ed.ok_or("no city open")?;
        ed.tile_centre(x, y).ok_or_else(|| format!("tile {x},{y} is not on the screen"))
    };
    match step {
        Step::Key(vk, mods, n) => {
            for _ in 0..*n {
                key_events(&mut out, *vk, *mods);
            }
        }
        Step::Text(t) => {
            for c in t.chars() {
                let (vk, mods) = key_of_char(c);
                if vk != 0 {
                    out.push(Event::Key(vk | mods));
                }
                out.push(Event::Char(c as u32));
            }
        }
        Step::Move(x, y) => {
            out.push(Event::Mouse(*x, *y, 0));
            out.push(Event::Move(*x, *y));
        }
        Step::Click(x, y, r) => press(&mut out, *x, *y, *r),
        Step::Tile(x, y) => {
            let (sx, sy) = at(*x, *y)?;
            out.push(Event::Mouse(sx, sy, 0));
            out.push(Event::Move(sx, sy));
        }
        Step::Pin(x, y, r) => {
            let (sx, sy) = at(*x, *y)?;
            press(&mut out, sx, sy, *r);
        }
        Step::RDrag(x, y, x2, y2) => {
            out.push(Event::Mouse(*x, *y, 2));
            out.push(Event::Click(*x, *y, true));
            let steps = 8;
            for i in 1..=steps {
                let (px, py) = (x + (x2 - x) * i / steps, y + (y2 - y) * i / steps);
                out.push(Event::Mouse(px, py, 2));
                out.push(Event::Move(px, py));
            }
            out.push(Event::Mouse(*x2, *y2, 0));
        }
        Step::Wheel(x, y, d) => out.push(Event::Wheel(*x, *y, *d)),
        Step::Close => out.push(Event::CloseRequested),
    }
    Ok(out)
}
