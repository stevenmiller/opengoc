// SPDX-License-Identifier: GPL-3.0-or-later
//! asset-viewer: browse the original game's graphics through the `formats` parsers.
//!
//!     cargo run --release -p asset-viewer -- [--game-dir <path>] [--list] [--png <index> <out.png> [--scale <n>]]
//!
//! Keys: Left/Right (or PgUp/PgDn) previous/next file; Up/Down scroll; Home first file; Esc quit;
//! F11 or Alt+Enter fullscreen. The window title names the file and what is shown.

use formats::{bmp, pal::Palette, people, spr, tyl, vehicles, GameDir};
use platform::window::{Event, Window};

const W: usize = 1024;
const H: usize = 768;
const BACKGROUND: u32 = 0x404040;

/// One browsable file and how to decode it.
#[derive(Debug, Clone)]
enum Asset {
    Spr(String),
    Tiles { path: String, size: usize, counted: bool },
    Locations(String),
    Bmp(String),
    Palette,
    /// `PeopleSprites*.dat`: `look` = None shows the raw sprites, else every animation's first frame in all
    /// directions, composed for that look.
    People { path: String, look: Option<usize> },
    /// `VehicleAndStreetFurnitureSprites*.dat`: raw sprites, or the first frame of every type/animation/direction.
    Vehicles { path: String, composed: bool },
}

impl Asset {
    fn name(&self) -> String {
        match self {
            Asset::Spr(p) | Asset::Tiles { path: p, .. } | Asset::Locations(p) | Asset::Bmp(p) => p.clone(),
            Asset::Palette => "Graphics/game.pal".into(),
            Asset::People { path, look: None } => format!("{path} (raw sprites)"),
            Asset::People { path, look: Some(l) } => format!("{path} (look {l}: animations x directions)"),
            Asset::Vehicles { path, composed: false } => format!("{path} (raw sprites)"),
            Asset::Vehicles { path, composed: true } => format!("{path} (types x animations x directions)"),
        }
    }
}

/// A decoded picture or list of pictures, in palette indices with their palette.
struct Pictures {
    items: Vec<(usize, usize, Vec<u8>)>,
    palette: Palette,
}

fn collect(g: &GameDir) -> Vec<Asset> {
    let mut out = vec![Asset::Palette];
    let mut files = Vec::new();
    let mut stack = vec![g.path("Graphics"), g.path("Tutorials")];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(g.root()) {
                files.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    files.sort_by_key(|f| f.to_lowercase());
    for f in files {
        let lower = f.to_lowercase();
        let file = lower.rsplit('/').next().unwrap_or("");
        if lower.ends_with(".spr") {
            out.push(Asset::Spr(f));
        } else if file.starts_with("peoplesprites") && lower.ends_with(".dat") {
            out.push(Asset::People { path: f.clone(), look: None });
            // the first look of each look group (see people.md)
            for look in [0, 108, 216, 324, 351, 378, 405] {
                out.push(Asset::People { path: f.clone(), look: Some(look) });
            }
        } else if file.starts_with("vehicleandstreetfurnituresprites") && lower.ends_with(".dat") {
            out.push(Asset::Vehicles { path: f.clone(), composed: true });
            out.push(Asset::Vehicles { path: f, composed: false });
        } else if lower.ends_with(".bmp") {
            out.push(Asset::Bmp(f));
        } else if file == "locations.tyl" {
            out.push(Asset::Locations(f));
        } else if lower.ends_with(".tyl") {
            let (size, counted) = match file {
                "medborders.tyl" => (20, true),
                "lowborders.tyl" => (32, true),
                "mediumroofs.tyl" => (20, false),
                _ => (32, false),
            };
            out.push(Asset::Tiles { path: f, size, counted });
        }
    }
    out
}

fn decode(g: &GameDir, a: &Asset, game_pal: &Palette) -> Result<Pictures, String> {
    let read = |p: &str| g.read(p).map_err(|e| e.to_string());
    let pal = game_pal.clone();
    Ok(match a {
        Asset::Palette => {
            // 16×16 swatches of 24 px
            let items = (0..256).map(|i| (24, 24, vec![i as u8; 24 * 24])).collect();
            Pictures { items, palette: pal }
        }
        Asset::Spr(p) => {
            let s = spr::parse(&read(p)?).map_err(|e| e.to_string())?;
            Pictures { items: s.into_iter().map(|s| (s.w as usize, s.h as usize, s.pixels)).collect(), palette: pal }
        }
        Asset::Tiles { path, size, counted } => {
            let d = read(path)?;
            let t = if *counted { tyl::parse_counted(&d, *size) } else { tyl::parse_raw(&d, *size) };
            Pictures { items: t.map_err(|e| e.to_string())?.into_iter().map(|t| (t.size, t.size, t.pixels)).collect(), palette: pal }
        }
        Asset::Locations(p) => {
            let t = tyl::parse_locations(&read(p)?).map_err(|e| e.to_string())?;
            Pictures { items: t.into_iter().map(|t| (32, 32, t.pixels)).collect(), palette: pal }
        }
        Asset::Bmp(p) => {
            let b = bmp::parse(&read(p)?).map_err(|e| e.to_string())?;
            Pictures { items: vec![(b.w, b.h, b.pixels)], palette: b.palette }
        }
        Asset::People { path, look } => {
            let ps = people::parse(&read(path)?).map_err(|e| e.to_string())?;
            let items = match look {
                None => ps.sprites.into_iter().map(|s| (s.w as usize, s.h as usize, s.pixels)).collect(),
                Some(l) => {
                    let mut items = Vec::new();
                    for (a, anim) in ps.anims.iter().enumerate() {
                        for d in 0..anim.dirs.len() {
                            items.push(compose(&ps.compose(*l, a, d, 0)));
                        }
                    }
                    items
                }
            };
            Pictures { items, palette: pal }
        }
        Asset::Vehicles { path, composed } => {
            let v = vehicles::parse(&read(path)?).map_err(|e| e.to_string())?;
            let items = if *composed {
                let mut items = Vec::new();
                for t in &v.types {
                    for a in &t.anims {
                        for frames in &a.dirs {
                            if let Some(f) = frames.first() {
                                items.push(compose(&f.sprites.iter().map(|&i| &v.sprites[i as usize]).collect::<Vec<_>>()));
                            }
                        }
                    }
                }
                items
            } else {
                v.sprites.into_iter().map(|s| (s.w as usize, s.h as usize, s.pixels)).collect()
            };
            Pictures { items, palette: pal }
        }
    })
}

/// Draws layered sprites (back to front) into one picture the size of their common frame box.
fn compose(layers: &[&spr::Sprite]) -> (usize, usize, Vec<u8>) {
    let fw = layers.iter().map(|s| s.frame_w.max(s.x + s.w)).max().unwrap_or(1).max(1) as usize;
    let fh = layers.iter().map(|s| s.frame_h.max(s.y + s.h)).max().unwrap_or(1).max(1) as usize;
    let mut px = vec![0u8; fw * fh];
    for s in layers {
        for r in 0..s.h as usize {
            for c in 0..s.w as usize {
                let v = s.pixels[r * s.w as usize + c];
                let (x, y) = (s.x as isize + c as isize, s.y as isize + r as isize);
                if v != 0 && x >= 0 && y >= 0 && (x as usize) < fw && (y as usize) < fh {
                    px[y as usize * fw + x as usize] = v;
                }
            }
        }
    }
    (fw, fh, px)
}

/// Lays the pictures out left to right, top to bottom, starting `scroll` rows down; returns the frame and the
/// number of rows in the whole layout.
fn render(p: &Pictures, scroll: usize, transparent_zero: bool) -> (Vec<u32>, usize) {
    let mut frame = vec![BACKGROUND; W * H];
    let rgb: Vec<u32> = (0..256).map(|i| {
        let c = p.palette.get(i as u8);
        (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32
    }).collect();
    // row layout
    let (mut x, mut row, mut row_h, mut y) = (0usize, 0usize, 0usize, 0usize);
    let mut placed = Vec::with_capacity(p.items.len());
    for (w, h, _) in &p.items {
        if x > 0 && x + w > W {
            y += row_h + 2;
            x = 0;
            row += 1;
            row_h = 0;
        }
        placed.push((x, y, row));
        x += (*w).max(1) + 2;
        row_h = row_h.max(*h);
    }
    let rows = row + 1;
    // first pixel row of the scrolled-to layout row
    let top = placed.iter().find(|pl| pl.2 >= scroll).map(|pl| pl.1).unwrap_or(0);
    for ((w, h, px), (x, y, _)) in p.items.iter().zip(&placed) {
        if *y < top {
            continue;
        }
        let y = y - top;
        for r in 0..*h {
            if y + r >= H {
                break;
            }
            for c in 0..*w {
                if x + c >= W {
                    break;
                }
                let v = px[r * w + c];
                if !(transparent_zero && v == 0) {
                    frame[(y + r) * W + x + c] = rgb[v as usize];
                }
            }
        }
    }
    (frame, rows)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let g = match GameDir::locate(&args) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let assets = collect(&g);
    if args.iter().any(|a| a == "--list") {
        for a in &assets {
            println!("{}", a.name());
        }
        return;
    }
    let pal_text = String::from_utf8_lossy(&g.read("Graphics/game.pal").expect("game.pal")).into_owned();
    let game_pal = Palette::parse_jasc(&pal_text).expect("game.pal");
    if let Some(i) = args.iter().position(|a| a == "--png") {
        // snapshot of one asset's first screen, without a window
        let index: usize = args[i + 1].parse().expect("--png <index> <out.png>");
        let a = &assets[index % assets.len()];
        let mut p = decode(&g, a, &game_pal).unwrap_or_else(|e| panic!("{}: {e}", a.name()));
        // --scale <n>: enlarge every picture n times (to inspect small sprites)
        if let Some(k) = args.iter().position(|a| a == "--scale").and_then(|k| args.get(k + 1)?.parse::<usize>().ok()) {
            for (w, h, px) in &mut p.items {
                *px = (0..*h * k).flat_map(|y| (0..*w * k).map(move |x| (y, x))).map(|(y, x)| px[y / k * *w + x / k]).collect();
                (*w, *h) = (*w * k, *h * k);
            }
        }
        let (frame, _) = render(&p, 0, !matches!(a, Asset::Bmp(_) | Asset::Palette));
        std::fs::write(&args[i + 2], platform::png::encode(&frame, W, H)).expect("write png");
        println!("{} -> {}", a.name(), args[i + 2]);
        return;
    }

    let win = Window::create("asset-viewer", W as u32, H as u32, 1, false).expect("window");
    win.set_system_cursor(true);
    let (mut index, mut scroll) = (0usize, 0usize);
    let mut dirty = true;
    let mut cache: Option<(usize, Result<Pictures, String>)> = None;
    while win.is_open() {
        if dirty {
            if cache.as_ref().map(|c| c.0) != Some(index) {
                cache = Some((index, decode(&g, &assets[index], &game_pal)));
            }
            let a = &assets[index];
            match &cache.as_ref().unwrap().1 {
                Ok(p) => {
                    let (frame, rows) = render(p, scroll, !matches!(a, Asset::Bmp(_) | Asset::Palette));
                    scroll = scroll.min(rows.saturating_sub(1));
                    win.set_title(&format!(
                        "[{}/{}] {} — {} picture(s), row {}/{}  (←/→ file, ↑/↓ scroll)",
                        index + 1, assets.len(), a.name(), p.items.len(), scroll + 1, rows
                    ));
                    win.present(frame, W as u32, H as u32);
                }
                Err(e) => {
                    win.set_title(&format!("[{}/{}] {} — ERROR: {e}", index + 1, assets.len(), a.name()));
                    win.present(vec![0x800000; W * H], W as u32, H as u32);
                }
            }
            dirty = false;
        }
        for e in win.poll_events(true) {
            if let Event::Key(k) = e {
                match k & 0xFFFF {
                    0x1B => win.close(),
                    0x27 | 0x22 => {
                        index = (index + 1) % assets.len();
                        scroll = 0;
                    }
                    0x25 | 0x21 => {
                        index = (index + assets.len() - 1) % assets.len();
                        scroll = 0;
                    }
                    0x28 => scroll += 1,
                    0x26 => scroll = scroll.saturating_sub(1),
                    0x24 => {
                        index = 0;
                        scroll = 0;
                    }
                    _ => continue,
                }
                dirty = true;
            }
        }
    }
}
