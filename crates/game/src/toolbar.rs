// SPDX-License-Identifier: GPL-3.0-or-later
//! The window frame and toolbar of the two map views: the street view (type 2, `StreetView_ctor` 0x706E30) and the
//! City Plan (type 0, `CityPlanView_ctor` 0x4EAD90), both opened full screen (frame at (0, 0), client w − 8 x
//! h − 25) with corner style `+0x44` = 2 (docs/systems/ui.md "Street view", "Window classes").
//!
//! - Frame: `Window_draw_frame` 0x736FA0 (winframe.rs). Its icon strip `+0x40` (street view 1, City Plan 3; the
//!   Rooftop view 2) is `WindowIcons.spr` frame `+0x40 − 1` (288 x 24 / 480 x 24) at (frame x + 4, frame y + 21),
//!   then frame 8 (32 x 24) every 32 pixels from strip width / 32 to client width / 32 (inclusive unless the
//!   client width is a multiple of 32); the client starts below the strip (`+0xBC` = y + 21 + 24) and loses its
//!   height (`+0xC0`).
//! - Strip hit test (`Window_hit_test` 0x735820): y in (frame y + 21, frame y + 21 + strip height], lx = x −
//!   frame x − 4: lx > strip width -> 0xB, else zone 100 + lx / 24. The close box: below the top edge (height of
//!   `Sprites.spr` frame 7) and above the client, lx < 0x19 -> zone 400 (style ≠ 3); `StreetView_update` 0x709380
//!   opens the quit box on it (`UI_open_quit_dialog` 0x738EB0).
//! - Pressed / lit buttons (`Window_draw_strip_button` 0x737990; the same switch in 0x736FA0 for the zone under the
//!   held mouse `+0x94`): frame (n − 1) at x + 4 + 24 (zone − 100) on the strip row, with n by strip: 1 -> zone − 0x5A
//!   for zone − 100 < 10, 0 for the own button 0x68; 2 / 3 -> zone − 0x5A for 100..0x6B, 0x15..0x1E for
//!   0x6C..0x75, 0 for the own button (2: 0x67, 3: 0x66). The street view lights Flip (0x6C) while Flip Screen
//!   waits for its block (`+0x148`, street_ui.rs), Help (0x65) in help mode (0x7C0BD8) and Remove Buildings (0x6D) while game `+0x984` == 0.
//! - Message buttons (0x482800, zones 0x198..0x19C in `StreetView_hit_test` 0x70BC00 and the City Plan's): at
//!   (client x + `+0x1C8` (street) / `+0x204` (plan), client y − 0x18), the offset = client width − 0x84 (0x7073D0,
//!   0x4EB0E0); `WindowIcons.spr` frame 5 (96 x 24), per log i frame 0x31 + i while its alert blinks (1 s on / 1 s
//!   off), 0x39 + i in state 2, then the override button at + 96: frame 0x35 (0x3D with the override on). Hit:
//!   y − client y in (−25, 0], x − client x − offset < 24 (k + 1) -> 0x198 + k.
//! - Tooltip ids (0x42B4C0 from the hit tests): street zone − 0x3D (100..0x6D: Pause 39 .. Remove Buildings 48),
//!   City Plan (0x4EE380) zone − 99 (1..18, its own button 3 "City Plan"), message buttons 0x54 + k.
//!
//! The street view's strip: Pause, Help, City Plan, Rooftop View, (Street View, own), Center on Headquarters,
//! Tagged Characters, Clear Tagged Windows, Flip Screen, Remove Buildings. The City Plan's: Pause, Help, (City
//! Plan, own), Rooftop View, Street View, Center on Headquarters, Tagged Characters, Clear Tagged Windows, then the
//! overlays Territory, Lieutenant's Area, Controlled Businesses, Land Value, Security, Hostility, Business Types,
//! Crime Hot Spots, Recent Events, Clear (by the tooltip order 1..18; the overlay zones 0x6C..0x74 are the flags
//! 0x800, 8, 0x20, 0x10, 0x80, 0x200, 0x100, 0x400, 0x40 by 0x4F01D0 / 0x759B90, which light them).
//! - Lit on the City Plan (0x4EE5B0, run 35 N5): Help (0x65) in help mode, the pick mode's 0x67 / 0x68, Pause (100)
//!   while paused (0x46B570), every set overlay's button (0x4F01D0); greyed ([`greyed`], 0x737CD0) after them.
//!   The Rooftop view the same (0x756FE0 / 0x759B90); the street view Flip, Remove Buildings, Pause, Help, greyed.

use crate::gfx::{Art, Frame};
use crate::winframe;

/// Corner style `+0x44` of both views.
pub const STYLE: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `+0x40` = 1.
    Street,
    /// `+0x40` = 3.
    Plan,
    /// `+0x40` = 2: the Rooftop view (type 1, rooftop.rs).
    Rooftop,
}

impl Kind {
    /// The strip id `+0x40`.
    pub fn strip(self) -> usize {
        match self {
            Kind::Street => 1,
            Kind::Plan => 3,
            Kind::Rooftop => 2,
        }
    }

    /// The view's own button (no pressed frame, no action).
    pub fn own(self) -> u32 {
        match self {
            Kind::Street => 0x68,
            Kind::Plan => 0x66,
            Kind::Rooftop => 0x67,
        }
    }
}

/// What a toolbar zone does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Pause,
    Help,
    CityPlan,
    Rooftop,
    StreetView,
    Headquarters,
    Tagged,
    ClearTagged,
    Flip,
    RemoveBuildings,
    /// City Plan overlay button 0..9 (Territory .. Clear).
    Overlay(u8),
    /// Message log 0..3 (`MessageLog_open`).
    Log(u8),
    MessageOverride,
    /// The close box (zone 400): the quit box.
    Quit,
}

/// The screen layout of a full-screen view: frame (0, 0, sw, sh), client (4, 21 + 24, sw − 8, sh − 25 − 24).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub sw: i32,
    pub sh: i32,
    pub strip_w: i32,
    pub strip_h: i32,
}

impl Layout {
    pub fn new(art: &Art, kind: Kind, sw: i32, sh: i32) -> Layout {
        let (strip_w, strip_h) = art.icons.get(kind.strip() - 1).map_or((24 * 12, 24), |s| (i32::from(s.w), i32::from(s.h)));
        Layout { sw, sh, strip_w, strip_h }
    }

    /// Client width `+0x58`.
    pub fn client_w(&self) -> i32 {
        self.sw - 2 * winframe::LEFT
    }

    /// Client top-left below the strip (`+0xB8/+0xBC`) and its size.
    pub fn client(&self) -> (i32, i32, i32, i32) {
        (winframe::LEFT, winframe::TOP + self.strip_h, self.client_w(), self.sh - winframe::TOP - winframe::LEFT - self.strip_h)
    }

    /// x of the message buttons (client x + client width − 0x84).
    pub fn messages_x(&self) -> i32 {
        winframe::LEFT + self.client_w() - 0x84
    }
}

/// The zone at (mx, my), or 0 outside the frame's strip row / close box. `edge` = height of `Sprites.spr` frame 7.
pub fn hit(l: &Layout, edge: i32, mx: i32, my: i32) -> u32 {
    let lx = mx - winframe::LEFT;
    let (_, cy, _, _) = l.client();
    // message buttons (checked after the base zones in 0x70BC00, but they win)
    let mk = mx - l.messages_x();
    if my - cy > -25 && my - cy < 1 && mk >= 0 && mk < 5 * 24 {
        return 0x198 + (mk / 24) as u32;
    }
    if my > winframe::TOP && my <= winframe::TOP + l.strip_h && lx >= 0 && mx < l.sw - winframe::LEFT {
        return if lx > l.strip_w { 0xB } else { 100 + (lx / 24) as u32 };
    }
    if my >= edge && my < winframe::TOP && lx >= 0 && lx < 0x19 {
        return 400;
    }
    0
}

/// The zone's action in a view.
pub fn action(kind: Kind, zone: u32) -> Action {
    if zone == kind.own() {
        return Action::None;
    }
    match (kind, zone) {
        (_, 400) => Action::Quit,
        (_, 0x198..=0x19B) => Action::Log((zone - 0x198) as u8),
        (_, 0x19C) => Action::MessageOverride,
        (_, 100) => Action::Pause,
        (_, 0x65) => Action::Help,
        (_, 0x66) => Action::CityPlan,
        (_, 0x67) => Action::Rooftop,
        (_, 0x68) => Action::StreetView,
        (_, 0x69) => Action::Headquarters,
        (_, 0x6A) => Action::Tagged,
        (_, 0x6B) => Action::ClearTagged,
        (Kind::Street, 0x6C) => Action::Flip,
        (Kind::Street, 0x6D) => Action::RemoveBuildings,
        (Kind::Plan | Kind::Rooftop, 0x6C..=0x75) => Action::Overlay((zone - 0x6C) as u8),
        _ => Action::None,
    }
}

/// Tooltip id of a zone (0 = none), as the hit tests request it with 0x42B4C0 (only while `DAT_007B3B7C` = 0):
/// street `StreetView_hit_test` 0x70BC00 (zones 100..0x6D: zone − 0x3D), City Plan 0x4EE380 (zones 100..0x75:
/// zone − 0x63), message buttons 0x54 + k. The view's own button is not excluded: the street's (0x68 -> 43) has no
/// text in `Tooltips.dat`, the City Plan's (0x66 -> 3) shows "City Plan". (0x709220 / 0x4EBDA0 map zones to
/// **help** topics, help.dat 1..8 / 0x1F6 / 500, not tooltips.)
pub fn tooltip(kind: Kind, zone: u32) -> u16 {
    match (kind, zone) {
        (_, 0x198..=0x19C) => (zone - 0x198 + 0x54) as u16,
        (Kind::Street, 100..=0x6D) => (zone - 0x3D) as u16,
        (Kind::Plan, 100..=0x75) => (zone - 99) as u16,
        // the Rooftop view's hit test 0x756DB0: zone − 0x50 (20..37, the same names again in Tooltips.dat)
        (Kind::Rooftop, 100..=0x75) => (zone - 0x50) as u16,
        _ => 0,
    }
}

/// `WindowIcons.spr` frame of a greyed strip button (0x737CD0, same place as 0x737990's).
pub const GREY_FRAME: usize = 0x4E;

/// The greyed strip buttons of the player's gang (game `+0x210`): without lieutenants (gang `+0x108`) the City Plan
/// (0x4F01D0) and the Rooftop view (0x759B90) grey Lieutenant's Area (0x6D) and, with no accountant (`+0x488`) and
/// no lawyer (`+0x48C`) either, Tagged Characters (0x6A); the street view (0x7074E0) greys 0x6A on the same three
/// tests. Drawn after the lit buttons (0x4F01D0 / 0x759B90 run at the end of their views' draws).
pub fn greyed(w: &sim::world::World, kind: Kind) -> Vec<u32> {
    let Some(g) = w.gangs.get(usize::from(w.values.g_505).min(w.gangs.len().saturating_sub(1))).map(|g| g.boss) else {
        return Vec::new();
    };
    let has = |field: &str| w.obj(g).child_list(field).iter().any(|k| !w.removed.contains(k));
    let (lts, staff) = (has("t1f_a"), has("t1a") || has("t1b"));
    match kind {
        Kind::Plan | Kind::Rooftop if !lts => if staff { vec![0x6D] } else { vec![0x6D, 0x6A] },
        Kind::Street if !lts && !staff => vec![0x6A],
        _ => Vec::new(),
    }
}

/// `WindowIcons.spr` frame of a pressed / lit strip button (0x737990), `None` for none.
pub fn button_frame(kind: Kind, zone: u32) -> Option<usize> {
    let n = match kind {
        Kind::Street if (100..110).contains(&zone) => zone - 0x5A,
        Kind::Plan | Kind::Rooftop if (100..=0x6B).contains(&zone) => zone - 0x5A,
        Kind::Plan | Kind::Rooftop if (0x6C..=0x75).contains(&zone) => zone - 0x6C + 0x15,
        _ => 0,
    };
    (n != 0 && zone != kind.own()).then(|| n as usize - 1)
}

/// State of the message buttons (0x482800): per list, the 5-second blink after a new message (GetTickCount() below
/// the deadline `+0xAC + 4 i` set by 0x481C20, lit on the global 1-s toggle 0x7C4744), state 2 (`+0xA0 + i`, set
/// while list i's filter `+0x8C + i` is on, 0x482B80; msglog.rs), the held button (`+0xA5 + i` = 3 while the view's
/// zone 0x198 + i is held, 0x4827E0 from the views' updates, lit without blinking) and the override flag `+0xA4`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Messages {
    /// Inside the 5-second window after a new message.
    pub blink: [bool; 4],
    /// The message button held (zone 0x198 + i).
    pub held: Option<usize>,
    pub filtered: [bool; 4],
    pub blink_on: bool,
    pub override_on: bool,
}

/// Draws the frame, the strip with its lit / pressed buttons and the message buttons; `title` centred in the
/// title bar (0x736FA0: y = (21 − font height) / 2 + 2).
pub fn draw(f: &mut Frame, art: &Art, kind: Kind, l: &Layout, title: &str, lit: &[u32], pressed: Option<u32>, greyed: &[u32], msgs: &Messages) {
    winframe::draw(f, &art.rgb, &art.sprites, 0, 0, l.client_w(), l.sh - winframe::TOP - winframe::LEFT, STYLE);
    if !title.is_empty() {
        // `Window_set_title` 0x7389C0(text, 0xFF, 0), placed by 0x736FA0 (winframe::draw_title: centred between the
        // corner sprite's inner edge and the right border, clipped to the title bar)
        winframe::draw_title(f, art, 0, 0, l.client_w(), STYLE, title, 0xFF, 0);
    }
    let icons = &art.icons;
    if icons.len() <= 0x3D {
        return;
    }
    let (x0, y0) = (winframe::LEFT, winframe::TOP);
    let saved = f.clip;
    let cw = l.client_w();
    // the strip and its buttons are clipped at the client's right edge (`+0xB0`, winframe::draw_strip), not at the
    // screen: the last 32-pixel tile reaches past the client into the frame's right border otherwise (measured: rows
    // 21..44, the border's 4 columns, docs/ui-parity.md "Street view and city plan toolbars")
    f.set_clip(0, 0, x0 + cw, l.sh);
    f.sprite(&art.rgb, &icons[kind.strip() - 1], x0, y0);
    let (from, to) = (l.strip_w / 32, if cw % 32 == 0 { cw / 32 - 1 } else { cw / 32 });
    for k in from..=to {
        f.sprite(&art.rgb, &icons[8], x0 + 32 * k, y0);
    }
    for &z in lit.iter().chain(pressed.iter()) {
        if let Some(fr) = button_frame(kind, z) {
            f.sprite(&art.rgb, &icons[fr], x0 + 24 * (z as i32 - 100), y0);
        }
    }
    // the greyed buttons (0x737CD0: `WindowIcons.spr` frame 0x4E at the button's place, drawn after the lit ones)
    if let Some(g) = icons.get(GREY_FRAME) {
        for &z in greyed {
            f.sprite(&art.rgb, g, x0 + 24 * (z as i32 - 100), y0);
        }
    }
    // message buttons
    let (mx, my) = (l.messages_x(), l.client().1 - 0x18);
    f.sprite(&art.rgb, &icons[5], mx, my);
    for i in 0..4 {
        let mut fr = 0;
        if msgs.filtered[i] {
            fr = 0x39 + i;
        }
        if msgs.blink[i] && msgs.blink_on {
            fr = 0x31 + i;
        }
        if msgs.held == Some(i) {
            fr = 0x31 + i;
        }
        if fr != 0 {
            f.sprite(&art.rgb, &icons[fr], mx + 24 * i as i32, my);
        }
    }
    f.sprite(&art.rgb, &icons[if msgs.override_on { 0x3D } else { 0x35 }], mx + 96, my);
    f.clip = saved;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art() -> Option<Art> {
        let args = ["--game-dir".to_string(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").to_string()];
        Art::load(&formats::GameDir::locate(&args).ok()?).ok()
    }

    #[test]
    fn zones_actions_tooltips() {
        let l = Layout { sw: 800, sh: 600, strip_w: 288, strip_h: 24 };
        assert_eq!(l.client(), (4, 45, 792, 551));
        assert_eq!(l.messages_x(), 664);
        assert_eq!(hit(&l, 4, 4, 30), 100);
        assert_eq!(hit(&l, 4, 4 + 24 * 9 + 5, 44), 0x6D);
        assert_eq!(hit(&l, 4, 4 + 290, 30), 0xB);
        assert_eq!(hit(&l, 4, 664, 30), 0x198);
        assert_eq!(hit(&l, 4, 664 + 4 * 24 + 1, 45), 0x19C);
        assert_eq!(hit(&l, 4, 10, 10), 400);
        assert_eq!(hit(&l, 4, 10, 2), 0, "the top edge is not the close box");
        assert_eq!(hit(&l, 4, 400, 300), 0);
        assert_eq!(action(Kind::Street, 0x66), Action::CityPlan);
        assert_eq!(action(Kind::Street, 0x68), Action::None);
        assert_eq!(action(Kind::Plan, 0x68), Action::StreetView);
        assert_eq!(action(Kind::Plan, 0x6F), Action::Overlay(3));
        assert_eq!(action(Kind::Plan, 400), Action::Quit);
        assert_eq!(tooltip(Kind::Street, 100), 39);
        assert_eq!(tooltip(Kind::Street, 0x6D), 48);
        assert_eq!(tooltip(Kind::Plan, 0x75), 18);
        assert_eq!(tooltip(Kind::Plan, 0x66), 3, "own button: \"City Plan\"");
        assert_eq!(tooltip(Kind::Street, 0x68), 43, "own button: id without text");
        assert_eq!(tooltip(Kind::Plan, 0x19B), 0x57);
        assert_eq!(button_frame(Kind::Street, 100), Some(9));
        assert_eq!(button_frame(Kind::Street, 0x6D), Some(0x12));
        assert_eq!(button_frame(Kind::Street, 0x68), None);
        assert_eq!(button_frame(Kind::Plan, 0x6B), Some(0x10));
        assert_eq!(button_frame(Kind::Plan, 0x6C), Some(0x14));
        assert_eq!(button_frame(Kind::Plan, 0x75), Some(0x1D));
        // the Rooftop view (strip 2, own button 0x67): tooltips zone − 0x50, overlays as the plan's
        assert_eq!(tooltip(Kind::Rooftop, 100), 20);
        assert_eq!(tooltip(Kind::Rooftop, 0x67), 23, "own button: \"Rooftop View\"");
        assert_eq!(tooltip(Kind::Rooftop, 0x75), 37);
        assert_eq!(tooltip(Kind::Rooftop, 0x198), 0x54);
        assert_eq!(action(Kind::Rooftop, 0x67), Action::None);
        assert_eq!(action(Kind::Rooftop, 0x66), Action::CityPlan);
        assert_eq!(action(Kind::Rooftop, 0x68), Action::StreetView);
        assert_eq!(action(Kind::Rooftop, 0x6C), Action::Overlay(0));
        assert_eq!(button_frame(Kind::Rooftop, 0x67), None);
        assert_eq!(button_frame(Kind::Rooftop, 0x68), Some(0xD));
        assert_eq!(button_frame(Kind::Rooftop, 0x6C), Some(0x14));
    }

    /// The strip and its buttons stop at the client's right edge (`+0xB0`): they must not paint over the frame's
    /// right border (4 pixels wide, rows 21..44), which `Window_draw_frame` 0x736FA0 draws (measured against the
    /// install's `WindowIcons.spr` and `Sprites.spr`: docs/ui-parity.md "Street view and city plan toolbars").
    #[test]
    fn strip_stops_at_the_client_edge() {
        let Some(art) = art() else { return };
        for kind in [Kind::Street, Kind::Plan, Kind::Rooftop] {
            let l = Layout::new(&art, kind, 800, 600);
            // the frame alone (Window_draw_frame 0x736FA0 draws the border at x = 4 + client_w = 796..800): the
            // strip must leave those four columns as this reference draw left them
            let mut frame = Frame::new(800, 600);
            crate::winframe::draw(&mut frame, &art.rgb, &art.sprites, 0, 0, l.client_w(), l.sh - crate::winframe::TOP - crate::winframe::LEFT, STYLE);
            let mut f = Frame { w: frame.w, h: frame.h, px: frame.px.clone(), clip: frame.clip, small: frame.small, mask: None, row_dirty: None, sharp: None };
            let msgs = Messages { blink: [true; 4], held: Some(3), filtered: [true; 4], blink_on: true, override_on: true };
            draw(&mut f, &art, kind, &l, "", &[0x6C, 0x74], Some(0x6D), &[0x6A], &msgs);
            for y in 21..45 {
                for x in 796..800 {
                    assert_eq!(
                        f.px[(y * 800 + x) as usize],
                        frame.px[(y * 800 + x) as usize],
                        "{kind:?}: the strip painted the border at {x},{y}"
                    );
                }
            }
            // the strip is drawn inside the client (the clip is exclusive at 796)
            assert!((4..796).any(|x| f.px[(21 * 800 + x) as usize] != 0));
        }
    }

    /// Both strips from the art (`toolbar_street.png` / `toolbar_plan.png` in the temp dir).
    #[test]
    fn render_toolbars() {
        let Some(art) = art() else { return };
        for (kind, w, name) in [(Kind::Street, 288, "street"), (Kind::Plan, 480, "plan")] {
            let l = Layout::new(&art, kind, 800, 600);
            assert_eq!((l.strip_w, l.strip_h), (w, 24));
            let mut f = Frame::new(800, 600);
            let msgs = Messages { blink: [true, false, false, false], held: None, filtered: [false, true, false, false], blink_on: true, override_on: false };
            draw(&mut f, &art, kind, &l, "", &[0x6C], Some(100), &[0x6A], &msgs);
            // the strip row is fully painted to the right frame edge
            let row = 21 + 12;
            let painted = (4..796).filter(|&x| f.px[(row * 800 + x) as usize] != 0).count();
            assert!(painted > 700, "{name}: {painted} strip pixels");
            // the client below stays untouched
            assert!(f.px[(300 * 800 + 400) as usize] == 0);
            let _ = std::fs::write(std::env::temp_dir().join(format!("toolbar_{name}.png")), platform::png::encode(&f.px, 800, 600));
        }
    }
    /// 0x4F01D0 / 0x759B90 / 0x7074E0: without lieutenants the City Plan greys Lieutenant's Area (0x6D) and, with
    /// no accountant and no lawyer either, Tagged Characters (0x6A); the street view only 0x6A. Frame 0x4E is drawn
    /// over the button (toolbar_greyed.png in the temp dir).
    #[test]
    fn greyed_buttons() {
        let Ok(g) = formats::GameDir::locate(&["--game-dir".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original").into()]) else { return };
        let (Some(art), Some(mut s)) = (art(), crate::testdata::session(&g, "Week 25.011")) else { return };
        assert_eq!(greyed(&s.world, Kind::Plan), Vec::<u32>::new());
        let boss = s.world.gangs[s.player()].boss;
        let lts: Vec<_> = s.world.obj(boss).child_list("t1f_a").to_vec();
        s.world.removed.extend(lts);
        let staff = !s.world.obj(boss).child_list("t1a").is_empty() || !s.world.obj(boss).child_list("t1b").is_empty();
        assert!(staff, "Week 25.011's player has an accountant or a lawyer");
        assert_eq!(greyed(&s.world, Kind::Plan), vec![0x6D]);
        assert_eq!(greyed(&s.world, Kind::Rooftop), vec![0x6D]);
        assert_eq!(greyed(&s.world, Kind::Street), Vec::<u32>::new());
        for f in ["t1a", "t1b"] {
            let k: Vec<_> = s.world.obj(boss).child_list(f).to_vec();
            s.world.removed.extend(k);
        }
        assert_eq!(greyed(&s.world, Kind::Plan), vec![0x6D, 0x6A]);
        assert_eq!(greyed(&s.world, Kind::Street), vec![0x6A]);
        let l = Layout::new(&art, Kind::Plan, 800, 600);
        let mut f = Frame::new(800, 600);
        draw(&mut f, &art, Kind::Plan, &l, "", &[], None, &greyed(&s.world, Kind::Plan), &Messages::default());
        let mut plain = Frame::new(800, 600);
        draw(&mut plain, &art, Kind::Plan, &l, "", &[], None, &[], &Messages::default());
        let differs = |x0: i32| (0..24).flat_map(|y| (0..24).map(move |x| (x, y))).any(|(x, y)| f.px[((21 + y) * 800 + x0 + x) as usize] != plain.px[((21 + y) * 800 + x0 + x) as usize]);
        assert!(differs(4 + 24 * 6) && differs(4 + 24 * 9), "0x6A and 0x6D greyed");
        assert!(!differs(4 + 24 * 7), "0x6B untouched");
        let _ = std::fs::write(std::env::temp_dir().join("toolbar_greyed.png"), platform::png::encode(&f.px, 800, 600));
    }
}
