// SPDX-License-Identifier: GPL-3.0-or-later
//! The front end's game set-up (front-end object `+0xA50..+0xA74`, 10 dwords) and gang-leader record (`+0x9FC`,
//! 0x54 bytes), docs/systems/ui.md "Front end".
//!
//! The original keeps both in its registry (`DEFAULT_*`, read by `Setup_describe`
//! 0x63AC90 and `MainMenu_init` 0x634B20); here they live for the run of the front end. Start Game copies the 10
//! dwords to the launch block (`+0x104C` = launch `+0x04`), which `Game_new_city` step 2 copies to game `+0x25A8`
//! (`sim` `World.game.settings.g_25a8`): objective, the three short-game targets (read by `GameEnd_check`
//! 0x666F40), screen resolution, economy / opponents bytes, money, hoods, businesses.

// `Setup_describe`'s lines: `fill` (one `%i` / `%s` place) and `joined` (a sentence the exe stores in two pieces).
use formats::tables::ui_text::{fill as filled, joined as fill};

/// The set-up block `+0xA50` (the registry defaults of 0x63AC90 when `DEFAULT_GAMETYPE` is missing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub rules: sim::city_rules::CityRules,
    /// `+0xA50`: 0 normal game, short game 1 Territory / 2 Wealth / 3 Power (game `+0x25A8` objective).
    pub objective: u8,
    /// `+0xA54`: short game Territory target, blocks (100..=500).
    pub territory: i32,
    /// `+0xA58`: short game Wealth target, dollars (100 000..=500 000, scrollbar 1000..5000 x 100).
    pub wealth: i32,
    /// `+0xA5C`: short game Power target, weeks (20..=100).
    pub power: i32,
    /// `+0xA60`: screen width 640 / 800 / 1024.
    pub res: i32,
    /// `+0xA64`: economy 0 Weak / 1 Normal / 2 Strong (game `+0x25BC`).
    pub economy: u8,
    /// `+0xA65`: opponents 0 Passive / 1 Normal / 2 Aggressive / 3 Random (game `+0x25BD`).
    pub opponents: u8,
    /// `+0xA68`: starting money, dollars (3000..=10 000, scrollbar 30..100 x 100; game `+0x25C0`).
    pub money: i32,
    /// `+0xA6C`: starting hoods 6..=10 (game `+0x25C4`).
    pub hoods: i32,
    /// `+0xA70`: businesses 1..=10 (registry `DEFAULT_TERRITORY`, game `+0x25C8`).
    pub businesses: i32,
}

impl Default for Setup {
    /// 0x63AC90 when the registry has no set-up yet: 0, 20, 100 000, 100, 640, 1, 1, 6000, 6, 1.
    fn default() -> Self {
        Setup { rules: Default::default(), objective: 0, territory: 100, wealth: 100_000, power: 20, res: 640, economy: 1, opponents: 1, money: 6000, hoods: 6, businesses: 1 }
    }
}

/// The economy and opponent words of the set-up summary: the exe's own strings (0x7B5CF0, 0x7B5D14; the
/// addresses of the `Setup_describe` 0x63AC90 block).
pub static ECONOMY: std::sync::LazyLock<[&str; 3]> = std::sync::LazyLock::new(|| {
    [formats::tables::ui_text::exe(0x7B5CF0), formats::tables::ui_text::exe(0x7B5CF8), formats::tables::ui_text::exe(0x7B5D00)]
});
pub static OPPONENTS: std::sync::LazyLock<[&str; 4]> = std::sync::LazyLock::new(|| {
    [
        formats::tables::ui_text::exe(0x7B5D14),
        formats::tables::ui_text::exe(0x7B5D1C),
        formats::tables::ui_text::exe(0x7B5D24),
        formats::tables::ui_text::exe(0x7B5D30),
    ]
});

/// `0x6A3C50`: "$1,234,567" (a minus sign before the dollar).
pub fn money(v: i32) -> String {
    let digits = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}${out}", if v < 0 { "-" } else { "" })
}

impl Setup {
    /// Restore Defaults on the Game Options page (handler of `+0x1ADC`): 640x480, economy Normal, opponents
    /// **Random**, money 60 x 100 (`DEFAULT_MONEY`), hoods 6 (`DEFAULT_HOODS`), businesses 1 (`DEFAULT_TERRITORY`),
    /// game type 0 (`DEFAULT_GAMETYPE`; registry writes 0x69E820 in this order, value names from the disassembly
    /// 0x63D846..0x63D899).
    pub fn restore_defaults(&mut self) {
        self.res = 640;
        self.economy = 1;
        self.opponents = 3;
        self.rules = Default::default();
        self.money = 6000;
        self.hoods = 6;
        self.businesses = 1;
        self.objective = 0;
    }

    /// `Setup_describe` 0x63AC90: the summary text shown by New Game (0x40, 200) and Game Options (0x40, 0x4E).
    pub fn summary(&self) -> String {
        // the exe's own sentences and lines (0x7B5B58 .. 0x7B5D38), the arguments in the original's places
        let first = match self.objective {
            1 => filled(0x7B5B84, &self.territory.to_string()),
            2 => fill(0x7B5BE8, 0x7B5C00, &money(self.wealth)),
            3 => filled(0x7B5C50, &self.power.to_string()),
            _ => formats::tables::ui_text::exe(0x7B5B58).to_string(),
        };
        let res = match self.res {
            640 => formats::tables::ui_text::exe(0x7B5CBC),
            800 => formats::tables::ui_text::exe(0x7B5CC4),
            _ => formats::tables::ui_text::exe(0x7B5CCC),
        };
        let eco = ECONOMY.get(usize::from(self.economy)).copied().unwrap_or(formats::tables::ui_text::exe(0x7B5D00));
        let opp = OPPONENTS.get(usize::from(self.opponents)).copied().unwrap_or(formats::tables::ui_text::exe(0x7B5D30));
        format!("{first}\n\n{}\n{}\n{}", filled(0x7B5CDA, res), filled(0x7B5D08, eco), filled(0x7B5D38, opp))
    }

    /// The 10 dwords that become game `+0x25A8..+0x25CC` (launch `+0x04`).
    pub fn to_g25a8(&self) -> [u32; 10] {
        [
            u32::from(self.objective),
            self.territory as u32,
            self.wealth as u32,
            self.power as u32,
            self.res as u32,
            u32::from(self.economy) | u32::from(self.opponents) << 8,
            self.money as u32,
            self.hoods as u32,
            self.businesses as u32,
            0,
        ]
    }
}

/// The gang-leader record `+0x9FC` (0x54 bytes; the launch record 0x902944 + 0x54 g of `Gang_init`): only the
/// fields the Change Details page edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leader {
    /// `+0x9FC & 0x7F`: 0 male, else female (`DEFAULT_GENDER`).
    pub female: bool,
    /// `+0xA08`: face bits 0-14 (`+0x24` of the person: face 0-5, hair 6-7, eyes 8-10, nose 11, mouth 12-14).
    pub face_bits: u32,
    /// `+0xA1C`: gang colour 0 red / 1 green / 2 blue / 3 gold (`DEFAULT_COLOUR`).
    pub colour: u8,
    /// `+0x9FD` (record `+0x01`): the name group (0x65D200 copies it from a loaded gang; the front end leaves 0).
    pub name_group: u8,
    /// `+0xA1D` / `+0xA2B` / `+0xA39` (13 characters each).
    pub first: String,
    pub last: String,
    pub nick: String,
    /// `+0xA48` / `+0xA4C`: the last male / female face index.
    pub male_face: u32,
    pub female_face: u32,
    /// `+0xE90` / `+0xE94`: the male / female look counters (0..=999) of the second arrow pair.
    pub look: [u32; 2],
}

/// Male face indices are 0..=0x18 without these (the arrows of `+0x1A74` / `+0x1A78` step over them).
const MALE_SKIP: [u32; 10] = [2, 5, 8, 0xB, 0xD, 0xE, 0x11, 0x14, 0x16, 0x17];
/// The first female face: `+0xAA0`, which `MainMenu_init` 0x634CCA sets through 0x647350 to the number of distinct
/// male faces of the 14 name groups of the front end's heads ([`crate::portrait::menu_male_face_count`]; 33 = 0x21
/// with the shipped Heads.dat, used before the heads are loaded). The arrows (0x63C0B2: female up 0x63CE3B, `> 0x32`
/// -> `+0xAA0`; down 0x63CD48, `< +0xAA0` -> 0x31) step the Heads face index itself (`face_bits & 0x3F`), so faces
/// below this are male heads.
pub fn female_first() -> u32 {
    crate::portrait::menu_male_face_count().unwrap_or(0x21)
}
/// The last female face (0x32; reached only going up, the down arrow wraps to 0x31).
pub const FEMALE_LAST: u32 = 0x32;

impl Default for Leader {
    /// `FE_page_new_game` 0x636C60 with no registry name: the install's default leader; colour `DEFAULT_COLOUR` 0 when absent
    /// (0x63A950). Face: 0x63A550 (from 0x63A7F0) makes a random face (`DEFAULT_GENDER` 0, `DEFAULT_ETHNICGROUP`
    /// `rand % 14`, then head / hair / eyes / nose / mouth `rand %` their counts from the face tables `+0x560`) only
    /// when `DEFAULT_GENDER` is missing. Unreachable: program state 0 (0x729735) calls `DataFiles_checksum` 0x5946E0,
    /// which on the first start (its done flag missing or 0) runs `Registry_write_defaults` 0x5949C0 = every face
    /// value 0 before any menu draws. So face 0 (all parts 0) here, as the port's empty registry
    /// (`prefs::LeaderPrefs::default`).
    fn default() -> Self {
        Leader {
            female: false,
            face_bits: 0,
            colour: 0,
            name_group: 0,
            first: formats::tables::exe::ExeTexts::install().leader_first.clone(),
            last: formats::tables::exe::ExeTexts::install().leader_second.clone(),
            nick: formats::tables::exe::ExeTexts::install().leader_nick.clone(),
            male_face: 0,
            female_face: female_first(),
            look: [0, 0],
        }
    }
}

impl Leader {
    /// `"%s \"%s\" %s"` of the New Game page.
    pub fn full_name(&self) -> String {
        format!("{} \"{}\" {}", self.first, self.nick, self.last)
    }

    fn set_face(&mut self, face: u32) {
        self.face_bits = self.face_bits & !0x3F | face & 0x3F;
        if self.female {
            self.female_face = face;
        } else {
            self.male_face = face;
        }
    }

    /// The sex button `+0x1A70` (faces 3 / 4): switches to the other sex's last face.
    pub fn toggle_sex(&mut self) {
        self.female = !self.female;
        let f = if self.female { self.female_face } else { self.male_face };
        self.set_face(f);
    }

    /// The face arrows `+0x1A74` (-1) / `+0x1A78` (+1). Male: 0..=0x18 wrapping, the skipped indices step once more
    /// in the arrow's direction (13 / 14 both go to 12 / 15); female: `female_first()..=0x32` wrapping.
    pub fn step_face(&mut self, d: i32) {
        let cur = if self.female { self.female_face } else { self.male_face } as i32;
        let next = if self.female {
            let n = cur + d;
            if n < female_first() as i32 {
                0x31
            } else if n > FEMALE_LAST as i32 {
                female_first() as i32
            } else {
                n
            }
        } else {
            // down: < 0 -> 0x18; up: > 0x17 -> 0 (so 0x18 is reached only from 0x16 / 0x17 or by wrapping down)
            let mut n = cur + d;
            if n < 0 {
                n = 0x18;
            } else if n > 0x17 {
                n = 0;
            }
            if MALE_SKIP.contains(&(n as u32)) {
                // 0xD / 0xE both go to 0xC going down and 0xF going up; 0x16 / 0x17 to 0x15 / 0x18
                n = match (n, d < 0) {
                    (0xD | 0xE, true) => 0xC,
                    (0xD | 0xE, false) => 0xF,
                    (0x16 | 0x17, true) => 0x15,
                    (0x16 | 0x17, false) => 0x18,
                    (m, true) => m - 1,
                    (m, false) => m + 1,
                };
            }
            n
        };
        self.set_face(next as u32);
    }

    /// The look arrows `+0x1A7C` (-1) / `+0x1A80` (+1): the counter (0..=999) of the current sex, then
    /// `Leader_face_parts` 0x6475D0 splits it into hair / eyes / nose / mouth by the face's part counts
    /// (`kinds` = Heads.dat face record `+0x10`, `+0x0C`, `+0x08`, `+0x14`). The original reads the counter through
    /// the byte table `+0xAA8` (0x6475F8), which 0x647350 fills with `+0xAA8 + i` = i (byte) for i < 1000 and
    /// nothing shuffles (no other writer), so the counter's low byte is used directly, as here.
    pub fn step_look(&mut self, d: i32, counts: [u32; 4]) {
        let k = usize::from(self.female);
        self.look[k] = (self.look[k] as i32 + d).clamp(0, 999) as u32;
        let v = self.look[k] & 0xFF;
        let [hair, eyes, nose, mouth] = counts.map(|c| c.max(1));
        let p0 = v % hair;
        let mut r = v / hair;
        let p1 = r % eyes;
        r /= eyes;
        let p2 = r % nose;
        r /= nose;
        let p3 = r % mouth;
        self.face_bits = self.face_bits & 0x3F | (p0 & 3) << 6 | (p1 & 7) << 8 | (p2 & 1) << 11 | (p3 & 7) << 12;
    }

    /// The leader as `sim::new_game::LeaderDetails` for `Gang_apply_leader` 0x669210.
    pub fn details(&self) -> sim::new_game::LeaderDetails {
        sim::new_game::LeaderDetails {
            first_name: self.first.clone(),
            second_name: self.last.clone(),
            nick_name: self.nick.clone(),
            sex: u8::from(self.female),
            name_group: self.name_group,
            face: self.face_bits & 0x7FFF,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_and_money() {
        assert_eq!(money(100_000), "$100,000");
        assert_eq!(money(-1234), "-$1,234");
        assert_eq!(money(5), "$5");
        // the summary is built from the exe's own lines: without an install there is nothing to compare
        if formats::tables::ui_text::exe(0x7B5B58) == formats::tables::ui_text::MISSING {
            return;
        }
        let mut s = Setup::default();
        let normal = formats::tables::ui_text::exe(0x7B5B58);
        let res = formats::tables::ui_text::exe(0x7B5CBC);
        let eco = ECONOMY[1];
        let opp = OPPONENTS[1];
        assert!(s.summary().starts_with(normal));
        assert!(s.summary().contains(res) && s.summary().contains(eco) && s.summary().contains(opp));
        s.objective = 2;
        assert!(s.summary().contains("$100,000"), "{}", s.summary());
        assert_eq!(s.to_g25a8()[..4], [2, 100, 100_000, 20]);
        s.restore_defaults();
        assert_eq!((s.opponents, s.money, s.objective), (3, 6000, 0));
    }

    /// 0x647350: `+0xAA0` (and `+0xA4C`) = the number of distinct male faces in the 14 name groups
    /// (`g_people +0x1C`).
    #[test]
    fn female_first_is_the_male_face_count() {
        let g = formats::GameDir::locate(&[]).unwrap_or_else(|_| formats::GameDir::new(std::path::PathBuf::new()));
        let Ok(d) = g.read("Graphics/Interface/640/Heads.dat") else { return };
        let heads = formats::heads::parse(&d).unwrap();
        // 33 (Heads faces 0..=32 male, 33..=59 female): the fallback of `female_first`
        assert_eq!(crate::portrait::male_face_count(&heads.parts), 33);
        assert_eq!(female_first(), 0x21);
    }

    #[test]
    fn face_arrows_skip() {
        let mut l = Leader::default();
        l.step_face(1);
        assert_eq!(l.male_face, 1);
        l.step_face(1);
        assert_eq!(l.male_face, 3);
        // 3 -> 2 is skipped down to 1
        l.step_face(-1);
        assert_eq!(l.male_face, 1);
        l.step_face(-1);
        l.step_face(-1);
        assert_eq!(l.male_face, 0x18);
        l.toggle_sex();
        assert!(l.female);
        assert_eq!(l.face_bits & 0x3F, female_first());
        l.step_face(-1);
        assert_eq!(l.female_face, 0x31);
    }
}
