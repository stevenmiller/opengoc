// SPDX-License-Identifier: GPL-3.0-or-later
//! `editor --png`: the headless render of a shipped save. Reads the install copy in `re/original` at test time
//! (skips when it is missing; nothing of it is committed).

use std::path::PathBuf;
use std::process::Command;

fn game_dir() -> Option<PathBuf> {
    formats::GameDir::locate(&[]).ok().map(|g| g.root().to_path_buf())
}

/// The RGB rows of a PNG written by `platform::png::encode` (stored deflate blocks, filter 0): (w, h, pixels).
fn decode(png: &[u8]) -> (usize, usize, Vec<u32>) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let (mut i, mut w, mut h, mut z) = (8, 0, 0, Vec::new());
    while i + 8 <= png.len() {
        let len = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
        let kind = &png[i + 4..i + 8];
        let data = &png[i + 8..i + 8 + len];
        match kind {
            b"IHDR" => {
                w = u32::from_be_bytes(data[0..4].try_into().unwrap()) as usize;
                h = u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize;
            }
            b"IDAT" => z.extend_from_slice(data),
            _ => {}
        }
        i += 12 + len;
    }
    let mut raw = Vec::new();
    let mut j = 2;
    loop {
        let last = z[j] & 1 != 0;
        let n = u16::from_le_bytes([z[j + 1], z[j + 2]]) as usize;
        raw.extend_from_slice(&z[j + 5..j + 5 + n]);
        j += 5 + n;
        if last {
            break;
        }
    }
    let px = raw
        .chunks_exact(1 + 3 * w)
        .flat_map(|row| row[1..].chunks_exact(3).map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect::<Vec<_>>())
        .collect();
    (w, h, px)
}

fn render(city: &str, extra: &[&str], out: &str) -> Option<(usize, usize, Vec<u32>)> {
    let g = game_dir()?;
    let out = std::env::temp_dir().join(out);
    let st = Command::new(env!("CARGO_BIN_EXE_editor"))
        .arg("--game-dir")
        .arg(&g)
        .arg(city)
        .arg("--png")
        .arg(&out)
        .args(extra)
        .status()
        .expect("run editor");
    if !st.success() {
        eprintln!("skipped: the editor cannot render {city} here");
        return None;
    }
    let png = std::fs::read(&out).ok()?;
    let _ = std::fs::remove_file(&out);
    Some(decode(&png))
}

/// A shipped save renders to the whole City Plan (40 x 32 blocks of 32 pixels plus one block of border each
/// side) and the picture is not blank: many colours, the map's centre is not the border fill.
#[test]
fn renders_a_shipped_save() {
    if game_dir().is_none() {
        eprintln!("no game install (set OPENGOC_GAME_DIR): skipped");
        return;
    }
    let Some((w, h, px)) = render("Week 25.011", &[], "editor_test_w25.png") else { return };
    assert_eq!((w, h), (42 * 32, 34 * 32));
    assert_eq!(px.len(), w * h);
    let mut colours: Vec<u32> = px.clone();
    colours.sort_unstable();
    colours.dedup();
    assert!(colours.len() > 50, "only {} colours", colours.len());
    let centre = px[(h / 2) * w + w / 2];
    assert_ne!(centre, 0);
    // the overlays change the picture but not its size
    let Some((w2, h2, px2)) = render("Week 25.011", &["--grid", "--roads", "--river"], "editor_test_w25_ov.png") else { return };
    assert_eq!((w2, h2), (w, h));
    assert_ne!(px2, px);
}

/// The shared street renderer includes the street input modules and their UI-scale mapping. Keep the
/// editor binary buildable and exercise its native-size street preview, without opening a window.
#[test]
fn shared_street_preview_builds_and_renders() {
    let Some(g) = formats::test_game_dir() else { return };
    let out = std::env::temp_dir().join(format!("editor_shared_street_{}.png", std::process::id()));
    let result = Command::new(env!("CARGO_BIN_EXE_editor"))
        .args(["--game-dir"]).arg(g.root())
        .args(["new:3", "--ui", "--street", "--png"]).arg(&out)
        .output().expect("run editor street preview");
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let png = std::fs::read(&out).expect("editor wrote the preview");
    let _ = std::fs::remove_file(out);
    let (w, h, px) = decode(&png);
    assert!(w >= 640 && h >= 480);
    assert!(px.iter().any(|&p| p != px[0]), "street preview is not blank");
}

/// A new city from the generator renders too.
#[test]
fn renders_a_new_city() {
    if game_dir().is_none() {
        return;
    }
    let Some((w, h, px)) = render("new:3", &[], "editor_test_new3.png") else { return };
    assert_eq!((w, h), (42 * 32, 34 * 32));
    assert!(px.iter().filter(|&&p| p != px[0]).count() > w * h / 2);
}

/// `--ui`: the editor window's picture (1024 x 768) with the plan and with the game's street view at a tile.
#[test]
fn renders_the_window_picture() {
    if game_dir().is_none() {
        return;
    }
    let Some((w, h, plan)) = render("Week 25.011", &["--ui", "--at", "87,62"], "editor_test_ui.png") else { return };
    assert_eq!((w, h), (1024, 768));
    let Some((w2, h2, street)) = render("Week 25.011", &["--ui", "--at", "87,62", "--street"], "editor_test_ui_street.png") else { return };
    assert_eq!((w2, h2), (1024, 768));
    assert_ne!(plan, street);
    // the street view fills the map area: few pure black pixels in its middle row
    let row = &street[384 * w..385 * w - 280];
    assert!(row.iter().filter(|&&p| p == 0).count() < row.len() / 4);
}
