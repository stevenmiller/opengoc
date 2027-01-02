// SPDX-License-Identifier: GPL-3.0-or-later
//! Independent credits use the notices shipped with this build and the selected pack.
use super::{gdi_width, wrap, Act, GameDir, Menu, MID};

const ROWS: usize = 13;
pub(super) const STEP: isize = ROWS as isize - 1;
const WIDTH: i32 = 436;
const GOLD: u32 = 0xF5CD82;

#[derive(Default)]
pub(super) struct Roll {
    lines: Vec<(String, u32)>,
    top: usize,
}

// Keep Markdown link titles. The full URLs and build instructions stay in the notices.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((before, link)) = rest.split_once("](") {
        let Some((_, after)) = link.split_once(')') else { break };
        out.push_str(before);
        rest = after;
    }
    out.push_str(rest);
    out.replace(['[', ']', '\\', '`'], "").replace("**", "")
}

impl Roll {
    fn add(&mut self, text: &str, ink: u32) {
        for line in wrap(text, WIDTH) {
            if gdi_width(false, &line) <= WIDTH {
                self.lines.push((line, ink));
                continue;
            }
            // A pack may include an unbroken filename wider than the panel.
            let mut part = String::new();
            for c in line.chars() {
                part.push(c);
                if gdi_width(false, &part) > WIDTH {
                    part.pop();
                    self.lines.push((part, ink));
                    part = c.to_string();
                }
            }
            self.lines.push((part, ink));
        }
    }

    fn fonts(&mut self, notices: &str) {
        self.add("Fonts", GOLD);
        for section in notices.split("\n## ") {
            let Some((title, body)) = section.split_once('\n') else { continue };
            if title.starts_with("Sharp text") {
                for line in body.lines() {
                    if let Some(font) = line.strip_prefix("- ") {
                        self.add(&font.split(':').next().unwrap().replace(", copyright ", " (c) "), 0xFFFFFF);
                    } else if let Some((license, _)) = line.split_once(" (`LICENSES/") {
                        self.add(license, 0xD4C4AC);
                    }
                }
            } else if title.contains("optional art build") {
                self.add(title, GOLD);
                for entry in body.trim().split("\n- ") {
                    let entry = plain(entry.trim_start_matches("- "));
                    if let Some((credit, _)) = entry.split_once("Project Authors") {
                        let credit = credit.split_whitespace().collect::<Vec<_>>().join(" ");
                        self.add(&format!("{credit} Project Authors").replace(", copyright ", " (c) "), 0xFFFFFF);
                    }
                }
            }
        }
    }

    fn pack(&mut self, manifest: &str, models: &[String]) {
        self.add("Asset pack", GOLD);
        for line in manifest.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let key = key.trim();
            let Ok(value) = serde_json::from_str::<String>(value.trim()) else { continue };
            match key {
                "licence" | "license" => self.add(&value, 0xFFFFFF),
                "provenance" => self.add(value.trim_end_matches("; see sound_provenance for audio credits"), 0xFFFFFF),
                "sound_provenance" => {
                    self.add("Music and sound", GOLD);
                    for entry in value.split("; ") {
                        let words: Vec<_> = entry.split_whitespace().filter(|w| !w.starts_with("https://")).collect();
                        self.add(&words.join(" ").replace(", CC BY", "  CC BY"), 0xFFFFFF);
                    }
                }
                _ if key.ends_with("_provenance") => self.add(&value, 0xFFFFFF),
                _ => {}
            }
        }
        if !models.is_empty() {
            self.add("Models", GOLD);
        }
        for file in models {
            for line in file.lines() {
                if line.contains(" by ") && !line.starts_with('-') && !line.starts_with(|c: char| c.is_ascii_digit()) {
                    self.add(&plain(line), 0xFFFFFF);
                }
            }
        }
    }

    fn load(g: &GameDir) -> Self {
        let mut roll = Self::default();
        roll.add("Project contributors", GOLD);
        for line in include_str!("../../../../AUTHORS.md").lines() {
            if let Some(entry) = line.strip_prefix("- **") {
                if let Some((name, _)) = entry.split_once("**") {
                    roll.add(name, 0xFFFFFF);
                }
            }
        }
        roll.add("", GOLD);
        roll.fonts(include_str!("../../../../THIRD_PARTY.md"));
        let read = |path: &str| String::from_utf8(g.pack_file(path).ok().flatten()?).ok();
        let models: Vec<_> = ["office-credits.md", "weapon-credits.md"].into_iter().filter_map(read).collect();
        let manifest = read("manifest.toml").unwrap_or_default();
        if !manifest.is_empty() || !models.is_empty() {
            roll.pack(&manifest, &models);
        }
        roll
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_notices_keep_creators_and_licences() {
        let mut roll = Roll::default();
        let manifest = r#"licence = "Sample licence"
sound_provenance = "Music by Composer; \"Bell\" by Artist, https://example.org/ CC BY 4.0""#;
        roll.pack(manifest, &["# Prop\n[Model](https://example.org) by Builder, [CC BY](https://example.org).".into()]);
        let text = roll.lines.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>().join(" ");
        for credit in ["Sample licence", "Music by Composer", "\"Bell\" by Artist", "CC BY 4.0", "Model by Builder"] {
            assert!(text.contains(credit), "{text}");
        }
        assert!(!text.contains("https"));
    }
}

impl Menu {
    pub(super) fn open_credits(&mut self) {
        self.credits = Some(Roll::load(&self.g));
        self.button(104, 370, 128, 24, "Page up", MID, Act::ScrollCredits(-STEP));
        self.button(256, 370, 128, 24, "Main menu", MID, Act::VideoDone);
        self.button(408, 370, 128, 24, "Page down", MID, Act::ScrollCredits(STEP));
        self.scroll_credits(0);
    }

    pub(super) fn scroll_credits(&mut self, delta: isize) {
        let Some(roll) = &mut self.credits else { return };
        let last = roll.lines.len().saturating_sub(ROWS);
        roll.top = roll.top.saturating_add_signed(delta).min(last);
        let top = roll.top;
        let total = roll.lines.len();
        let rows = roll.lines.iter().skip(top).take(ROWS).cloned().collect::<Vec<_>>();
        self.enable(Act::ScrollCredits(-STEP), top > 0);
        self.enable(Act::ScrollCredits(STEP), top < last);
        self.labels.clear();
        self.label_ink(102, 81, WIDTH, "OpenGOC / Credits", GOLD);
        for (i, (line, ink)) in rows.iter().enumerate() {
            self.label_ink(102, 116 + 18 * i as i32, WIDTH, line, *ink);
        }
        self.label_ink(443, 81, 95, &format!("{}-{} of {total}", top + 1, top + rows.len()), 0xD4C4AC);
    }
}
