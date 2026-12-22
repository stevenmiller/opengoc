// SPDX-License-Identifier: GPL-3.0-or-later
//! The built-in minimap mod: a small map panel in the street view and on the City Plan. Drawn from the
//! snapshot only: the copied tile grid (classified street / building / other with the street drawing's own
//! rule), the copied camera, and the actor positions / gang bits. Its presentation colours, its `scale` /
//! `size` / `corner` settings and the place it is dragged to are the mod's own (no game palette values, no
//! game data).
//!
//! The panel sits at the **bottom left** by default, clear of the toolbar at the top and the clock at the
//! bottom right, and it moves like the game's clock panel does (`clock::ClockPanel::press` / `drag_to` /
//! `release`): a left press on the panel grabs it (`grab = panel - mouse`), a move with the button held
//! follows it (clamped to the frame), and the release ends the drag. The press, the moves and the release
//! are all consumed, so a drag never reaches the street under the panel — no selection, no order. A press
//! and release without a move (under [`CLICK_SLOP`] pixels) is a click: the street view's camera is
//! centred on the map tile under that point, through the view's own `centre_on_tile` path (a pure view
//! change). The place is remembered per profile by writing the mod's own `x` / `y` settings
//! ([`Mod::settings_writes`] → the manager persists them), and clamped to the frame when it is read back.

use crate::overlay::{
    ActorSnapshot, DrawContext, InputEvent, InputResult, Mod, PlanCam, Request, Settings, StreetCam, TileClass,
    ViewKind, WorldSnapshot,
};
use crate::registry::MINIMAP_SETTINGS;

// The minimap's own presentation colours.
const BG: u32 = 0x18181c;
const BUILDING: u32 = 0x3a3a3e;
const STREET: u32 = 0x28282c;
const EDGE: u32 = 0x606068;
const PLAYER: u32 = 0x40c040;
const OTHER_HOOD: u32 = 0xc04848;
const FOR_HIRE: u32 = 0xc0c040;
const VEHICLE: u32 = 0x4080c0;
/// People who are not hoods (civilians, law officers): dim, so the hoods stand out.
const CIVILIAN: u32 = 0x6a6a72;
/// The City Plan's own window on the map (the plan view's visible rectangle), as an outline.
const PLAN_VIEW: u32 = 0x8080d0;
/// The grab handle's dots (top right of the panel): they say the panel can be dragged.
const HANDLE: u32 = 0xa0a0b0;

/// Margin from the screen's edge.
const MARGIN: i32 = 8;
/// A press and release closer than this (in frame pixels) is a click, not a drag.
pub const CLICK_SLOP: i32 = 4;

/// The panel's size setting: half the shown tile window, in tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelSize {
    Small,
    Medium,
    Large,
}

impl PanelSize {
    fn parse(v: &str) -> PanelSize {
        match v {
            "small" => PanelSize::Small,
            "large" => PanelSize::Large,
            _ => PanelSize::Medium,
        }
    }

    /// The half-width of the shown tile window (medium is the old 31).
    fn radius(self) -> i32 {
        match self {
            PanelSize::Small => 23,
            PanelSize::Medium => 31,
            PanelSize::Large => 47,
        }
    }
}

/// Which corner the panel sits in until it is dragged (the `corner` setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    fn panel_corner(self) -> crate::overlay::PanelCorner {
        match self {
            Corner::TopLeft => crate::overlay::PanelCorner::TopLeft,
            Corner::TopRight => crate::overlay::PanelCorner::TopRight,
            Corner::BottomLeft => crate::overlay::PanelCorner::BottomLeft,
            Corner::BottomRight => crate::overlay::PanelCorner::BottomRight,
        }
    }

    fn parse(v: &str) -> Corner {
        match v {
            "tr" => Corner::TopRight,
            "br" => Corner::BottomRight,
            "tl" => Corner::TopLeft,
            _ => Corner::BottomLeft,
        }
    }

    /// The panel's top-left for a `side`-pixel panel on a `w` x `h` frame.
    fn at(self, w: i32, h: i32, side: i32) -> (i32, i32) {
        match self {
            Corner::TopLeft => (MARGIN, MARGIN),
            Corner::TopRight => (w - side - MARGIN, MARGIN),
            Corner::BottomLeft => (MARGIN, h - side - MARGIN),
            Corner::BottomRight => (w - side - MARGIN, h - side - MARGIN),
        }
    }
}

/// The drag in progress (the clock panel's own rule: the grab offset, and whether the pointer moved).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    /// Panel minus mouse, so the panel keeps its place under the pointer.
    grab: (i32, i32),
    /// The press point: a release near it is a click, not a drag.
    press: (i32, i32),
    moved: bool,
}

/// The minimap (read-only): street view and City Plan.
pub struct Minimap {
    /// Pixels per tile (1..=4).
    scale: i32,
    size: PanelSize,
    corner: Corner,
    /// The dragged place (frame pixels, top left), when the profile has one.
    pos: Option<(i32, i32)>,
    drag: Option<Drag>,
    /// The panel's last drawn place and side, and what it showed (hit tests use the picture the player sees).
    panel: (i32, i32, i32),
    /// Maximum top-left position in the last drawn frame's unobscured map area.
    max_pos: (i32, i32),
    shown: bool,
    /// The map tile at the panel's centre when it was last drawn (a click maps through it).
    centre: (i32, i32),
    /// The settings the last interaction asks to remember (`x`, `y`).
    writes: Vec<(String, String)>,
}

impl Minimap {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(Minimap {
            scale: 2,
            size: PanelSize::Medium,
            corner: Corner::BottomLeft,
            pos: None,
            drag: None,
            panel: (0, 0, 0),
            max_pos: (0, 0),
            shown: false,
            centre: (0, 0),
            writes: Vec::new(),
        })
    }

    /// The dot of an actor, or `None` for the things the street projection also carries but a map does not
    /// need (projectiles, bird flocks, marker effects): only people and vehicles get a dot.
    fn dot_colour(a: &ActorSnapshot, player_gang: u8) -> Option<u32> {
        if a.is_vehicle {
            return Some(VEHICLE);
        }
        if (0x1C..=0x1F).contains(&a.class) {
            let gang = (a.flags & 0x1F) as u8;
            return Some(if gang == player_gang {
                PLAYER
            } else if gang == 0xF {
                FOR_HIRE
            } else {
                OTHER_HOOD
            });
        }
        (0x0F..=0x1B).contains(&a.class).then_some(CIVILIAN)
    }

    /// Someone else's man inside a building: no dot. The game's own overhead map draws people on streets only
    /// (0x756FE0), and a knot of dots indoors would pin a headquarters nobody has found.
    fn hidden_indoors(a: &ActorSnapshot, snap: &WorldSnapshot) -> bool {
        !a.is_vehicle
            && (0x1A..=0x1F).contains(&a.class)
            && (a.flags & 0x1F) as u8 != snap.player_gang
            && snap.tiles.classify(i32::from(a.x), i32::from(a.y)) != TileClass::Street
    }

    fn radius(&self) -> i32 {
        self.size.radius()
    }

    fn side(&self) -> i32 {
        (2 * self.radius() + 1) * self.scale.clamp(1, 4)
    }

    fn clamp_pos(&self, x: i32, y: i32) -> (i32, i32) {
        (x.clamp(0, self.max_pos.0), y.clamp(0, self.max_pos.1))
    }

    /// The panel's top-left for a `w` x `h` frame: the dragged place (clamped, so a smaller window or a
    /// changed scale can never push it off the frame), else the corner setting.
    fn place(&self, w: i32, h: i32) -> (i32, i32) {
        let side = self.side();
        let (mx, my) = ((w - side).max(0), (h - side).max(0));
        match self.pos {
            Some((x, y)) => (x.clamp(0, mx), y.clamp(0, my)),
            None => {
                let (x, y) = self.corner.at(w, h, side);
                (x.clamp(0, mx), y.clamp(0, my))
            }
        }
    }

    /// Whether a frame point is on the drawn panel (the picture the player sees).
    fn hit(&self, x: i32, y: i32) -> bool {
        let (px, py, side) = self.panel;
        self.shown && side > 0 && x >= px && y >= py && x < px + side && y < py + side
    }

    /// The map tile under a frame point of the drawn panel (the inverse of `tile_to_px`).
    fn tile_at(&self, x: i32, y: i32) -> (i32, i32) {
        let (px, py, _) = self.panel;
        let cell = self.scale.clamp(1, 4);
        let r = self.radius();
        (self.centre.0 - r + (x - px).div_euclid(cell), self.centre.1 - r + (y - py).div_euclid(cell))
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        self.shown = false;
        // The centre the panel shows and the plan window it outlines, by view (both from copied fields).
        let (centre, view_tiles) = match snap.view {
            ViewKind::Street => match snap.street {
                Some(StreetCam { centre_tile, .. }) => (centre_tile, snap.street_view_tiles),
                None => return,
            },
            ViewKind::Plan => match snap.plan {
                Some(PlanCam { centre_tile, view_tiles }) => (centre_tile, Some(view_tiles)),
                None => return,
            },
            _ => return,
        };
        let (cx, cy) = centre;
        self.centre = centre;
        let cell = self.scale.clamp(1, 4);
        let r = self.radius();
        let side = self.side();
        // With the optional bottom HUD, keep the minimap in the unobscured map area; a saved
        // dragged place is clamped into it on every draw (including after a profile switch).
        let (frame_w, frame_h) = (ctx.width(), ctx.height() - snap.reserved_bottom);
        self.max_pos = ((frame_w - side).max(0), (frame_h - side).max(0));
        // the pack's stacking rule places the panel (the host's slot); a dragged place keeps its own
        let (px, py) = match self.pos {
            None => match snap.panel("minimap") {
                Some(r) => (r.x, r.y),
                None => self.place(frame_w, frame_h),
            },
            Some(_) => self.place(frame_w, frame_h),
        };
        self.panel = (px, py, side);
        self.shown = true;
        ctx.fill(px - 1, py - 1, side + 2, side + 2, BG);

        // Tiles first (dim background), then actors on top.
        for ty in (cy - r)..=(cy + r) {
            for tx in (cx - r)..=(cx + r) {
                let (sx, sy) = tile_to_px(tx, ty, cx, cy, px, py, cell, r);
                let c = match snap.tiles.classify(tx, ty) {
                    TileClass::Street => STREET,
                    TileClass::Building => BUILDING,
                    TileClass::Other | TileClass::None => continue,
                };
                ctx.fill(sx, sy, cell, cell, c);
            }
        }

        // The plan view's own window, as an outline from the camera's copied size (clipped to the panel).
        if let Some((vw, vh)) = view_tiles {
            let (x0, y0) = tile_to_px(cx - vw / 2, cy - vh / 2, cx, cy, px, py, cell, r);
            let (x1, y1) = tile_to_px(cx + (vw + 1) / 2, cy + (vh + 1) / 2, cx, cy, px, py, cell, r);
            let (x0, y0) = (x0.max(px), y0.max(py));
            let (x1, y1) = (x1.min(px + side), y1.min(py + side));
            if x1 > x0 && y1 > y0 {
                ctx.rect(x0, y0, x1 - x0, y1 - y0, PLAN_VIEW);
            }
        }

        for a in &snap.actors {
            if !within_radius(a.x, a.y, cx, cy, r) {
                continue;
            }
            if Self::hidden_indoors(a, snap) {
                continue;
            }
            let Some(c) = Self::dot_colour(a, snap.player_gang) else { continue };
            let (sx, sy) = tile_to_px(i32::from(a.x), i32::from(a.y), cx, cy, px, py, cell, r);
            ctx.fill(sx, sy, cell, cell, c);
        }

        ctx.rect(px - 1, py - 1, side + 2, side + 2, EDGE);
        // The grab handle: three dots in the panel's top-right corner (the clock panel's own "this moves"
        // cue; the dots are the mod's presentation, not game art).
        let hx = px + side - 12;
        for k in 0..3 {
            ctx.fill(hx + k * 4, py + 4, 2, 2, HANDLE);
        }
    }
}

/// Tile (tx, ty) to the minimap pixel of its top-left, centred on the camera tile (cx, cy).
fn tile_to_px(tx: i32, ty: i32, cx: i32, cy: i32, px: i32, py: i32, cell: i32, radius: i32) -> (i32, i32) {
    (px + (tx - (cx - radius)) * cell, py + (ty - (cy - radius)) * cell)
}

fn within_radius(tx: i16, ty: i16, cx: i32, cy: i32, radius: i32) -> bool {
    (i32::from(tx) - cx).unsigned_abs() <= radius as u32 && (i32::from(ty) - cy).unsigned_abs() <= radius as u32
}

impl Mod for Minimap {
    fn init(&mut self, settings: &Settings) {
        self.scale = MINIMAP_SETTINGS[0].resolve(settings).parse().unwrap_or(2);
        self.size = PanelSize::parse(MINIMAP_SETTINGS[1].resolve(settings));
        self.corner = Corner::parse(MINIMAP_SETTINGS[2].resolve(settings));
        let n = |k: &str| settings.get(k).and_then(|v| v.trim().parse::<i32>().ok());
        self.pos = match (n("x"), n("y")) {
            (Some(x), Some(y)) => Some((x, y)),
            _ => None,
        };
        self.drag = None;
        self.panel = (0, 0, 0);
        self.shown = false;
        self.writes.clear();
    }

    fn input(&mut self, e: InputEvent) -> InputResult {
        match e {
            // A press on the panel grabs it: consumed, so the street under it gets no selection and no order.
            InputEvent::Click { x, y, right: false } if self.hit(x, y) => {
                let (px, py, _) = self.panel;
                self.drag = Some(Drag { grab: (px - x, py - y), press: (x, y), moved: false });
                InputResult::CONSUMED
            }
            // With the button held the panel follows the mouse, as the clock panel does (clamped in `place`).
            InputEvent::MouseMove { x, y, left } => match self.drag {
                Some(_) if !left => {
                    // The button came up where no release reached us (a lost focus): end the drag, no click.
                    self.drag = None;
                    InputResult::CONSUMED
                }
                Some(d) => {
                    self.pos = Some(self.clamp_pos(x + d.grab.0, y + d.grab.1));
                    if (x - d.press.0).abs() > CLICK_SLOP || (y - d.press.1).abs() > CLICK_SLOP {
                        self.drag = Some(Drag { moved: true, ..d });
                    }
                    InputResult::CONSUMED
                }
                None => InputResult::NONE,
            },
            InputEvent::Release { x, y } => match self.drag.take() {
                Some(d) => {
                    self.pos = Some(self.clamp_pos(x + d.grab.0, y + d.grab.1));
                    if d.moved {
                        // Remember the place: the manager writes the mod's own x / y into the profile.
                        let (px, py) = self.pos.unwrap_or((0, 0));
                        self.writes.push(("x".to_string(), px.to_string()));
                        self.writes.push(("y".to_string(), py.to_string()));
                        InputResult::CONSUMED
                    } else {
                        // A click, not a drag: centre the street view on the tile under the point (a pure
                        // camera move through the view's own `centre_on_tile`).
                        let (tx, ty) = self.tile_at(x, y);
                        InputResult::request(Request::Recentre { x: tx, y: ty })
                    }
                }
                None => InputResult::NONE,
            },
            _ => InputResult::NONE,
        }
    }

    fn draw(&mut self, ctx: &mut dyn DrawContext, snap: &WorldSnapshot) {
        self.draw(ctx, snap);
    }

    /// The panel's size and preferred corner (the pack's stacking rule places it; a dragged place overrides).
    fn panel(&self) -> Option<crate::overlay::PanelSpec> {
        if self.pos.is_some() {
            return None;
        }
        Some(crate::overlay::PanelSpec { w: self.side(), h: self.side(), corner: self.corner.panel_corner() })
    }

    fn settings_writes(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.writes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{ActorSnapshot, PlanCam, StreetCam, TileGrid, ViewKind};

    fn grid(w: i32, h: i32) -> TileGrid {
        let n = (w * h) as usize;
        TileGrid { w, h, kind: vec![0; n], street_kind: vec![0; n] }
    }

    fn actor(class: u8, flags: u32, vehicle: bool) -> ActorSnapshot {
        ActorSnapshot {
            id: 0,
            obj_id: 0,
            class,
            x: 0,
            y: 0,
            sub_x: 0,
            sub_y: 0,
            look: 0,
            facing: 0,
            facing2: 0,
            frame: 0,
            action: 0,
            anim: 0,
            life: 0,
            flags,
            seen: [0; 4],
            order_mark: false,
            weapon: 0,
            goal_kind: None,
            fight_health: None,
            fight_stance: 0,
            rider_id: None,
            height: 0,
            is_vehicle: vehicle,
            is_train: false,
        }
    }

    fn street_snap(centre: (i32, i32)) -> WorldSnapshot {
        let mut snap = WorldSnapshot::default();
        snap.view = ViewKind::Street;
        snap.street = Some(StreetCam { centre_tile: centre, zoom_quarters: 4, pointer: None, client: (0, 0) });
        snap.street_view_tiles = Some((9, 6));
        snap.tiles = grid(256, 256);
        snap
    }

    #[test]
    fn classification_matches_the_street_rule() {
        let mut g = grid(2, 2);
        // (0,0): kind 0, street_kind 0 -> street
        // (1,0): kind 0, street_kind 0x40 -> building (kind 0 but not a street-kind)
        g.street_kind[1] = 0x40;
        // (0,1): kind 5 -> building
        g.kind[2] = 5;
        // (1,1): kind 20 -> other
        g.kind[3] = 20;
        assert_eq!(g.classify(0, 0), TileClass::Street);
        assert_eq!(g.classify(1, 0), TileClass::Building);
        assert_eq!(g.classify(0, 1), TileClass::Building);
        assert_eq!(g.classify(1, 1), TileClass::Other);
        assert_eq!(g.classify(2, 2), TileClass::None);
    }

    #[test]
    fn dot_colour_uses_gang_bits_and_kind() {
        assert_eq!(Minimap::dot_colour(&actor(0x1C, 0x3, false), 3), Some(PLAYER));
        assert_eq!(Minimap::dot_colour(&actor(0x1D, 0x1, false), 3), Some(OTHER_HOOD));
        assert_eq!(Minimap::dot_colour(&actor(0x1F, 0xF, false), 3), Some(FOR_HIRE));
        assert_eq!(Minimap::dot_colour(&actor(0x0F, 0x3, false), 3), Some(CIVILIAN), "a civilian, not a hood");
        assert_eq!(Minimap::dot_colour(&actor(0x0D, 0x3, true), 3), Some(VEHICLE));
        assert_eq!(Minimap::dot_colour(&actor(0x05, 0x0, false), 3), None, "a projectile gets no dot");
        assert_eq!(Minimap::dot_colour(&actor(0x06, 0x0, false), 3), None, "a bird flock gets no dot");
    }

    #[test]
    fn a_rival_inside_a_building_gets_no_dot() {
        let mut snap = street_snap((50, 60));
        snap.player_gang = 3;
        snap.tiles.kind[60 * 256 + 50] = 2;
        let at = |class, flags, x| ActorSnapshot { x, y: 60, ..actor(class, flags, false) };
        // a rival boss, his man and a man for hire: hidden indoors, drawn on the street next door
        for (class, flags) in [(0x1E, 1), (0x1D, 1), (0x1D, 0xF)] {
            assert!(Minimap::hidden_indoors(&at(class, flags, 50), &snap));
            assert!(!Minimap::hidden_indoors(&at(class, flags, 51), &snap));
        }
        assert!(!Minimap::hidden_indoors(&at(0x1D, 3, 50), &snap), "the player's own man");
        let dots = |snap: &WorldSnapshot| {
            let mut ctx = MockCtx::default();
            test_map().draw(&mut ctx, snap);
            ctx.calls.len()
        };
        let empty = dots(&snap);
        snap.actors = vec![at(0x1E, 1, 50)];
        assert_eq!(dots(&snap), empty);
        snap.actors = vec![at(0x1E, 1, 51)];
        assert_eq!(dots(&snap), empty + 1);
    }

    #[test]
    fn street_minimap_outlines_the_visible_viewport() {
        let snap = street_snap((50, 60));
        let mut ctx = MockCtx::default();
        let mut m = test_map();
        m.init(&Settings::new());
        m.draw(&mut ctx, &snap);

        let (px, py, side) = m.panel;
        // A 9x6-tile viewport at 2 px/tile is centred on (50,60); 1 px is the cell-edge stroke.
        let x0 = px + (31 - 4) * 2;
        let y0 = py + (31 - 3) * 2;
        assert!(ctx.calls.iter().any(|c| c == &format!("rect {x0},{y0} 18x12")), "street viewport outline: {:?}", ctx.calls);
        assert!(ctx.calls.iter().any(|c| c == &format!("rect {},{} {}x{}", px - 1, py - 1, side + 2, side + 2)), "panel outline remains visible");
    }

    #[test]
    fn only_draws_in_the_views_it_has_a_camera_for() {
        let mut snap = WorldSnapshot::default();
        snap.view = ViewKind::Plan;
        let mut ctx = MockCtx::default();
        let mut m = Minimap::new_boxed();
        m.draw(&mut ctx, &snap);
        assert!(ctx.calls.is_empty(), "no plan camera: nothing drawn");

        snap.plan = Some(PlanCam { centre_tile: (10, 10), view_tiles: (5, 4) });
        m.draw(&mut ctx, &snap);
        assert!(ctx.calls.iter().any(|c| c.starts_with("rect")), "the plan window outline");
    }

    #[test]
    fn the_default_place_is_the_bottom_left_clear_of_toolbar_and_clock() {
        let snap = street_snap((5, 5));
        let mut m = Minimap { scale: 2, size: PanelSize::Medium, corner: Corner::BottomLeft, pos: None, drag: None, panel: (0, 0, 0), max_pos: (0, 0), shown: false, centre: (0, 0), writes: Vec::new() };
        m.init(&Settings::new());
        let mut ctx = MockCtx::default();
        m.draw(&mut ctx, &snap);
        let side = 63 * 2;
        assert_eq!(ctx.calls[0], format!("fill {} {}x{}", format!("{},{}", MARGIN - 1, 600 - side - MARGIN - 1), side + 2, side + 2));
        // Well below the toolbar (the top ~45 px) and left of the clock (the bottom right).
        let (px, py, s) = m.panel;
        assert_eq!((px, py, s), (MARGIN, 600 - side - MARGIN, side));
        assert!(py > 45, "the toolbar is at the top");
        assert!(px + side < 800 - 100, "the clock is at the bottom right");
    }

    #[test]
    fn a_dragged_place_is_used_clamped_and_remembered() {
        let snap = street_snap((5, 5));
        let mut ctx = MockCtx::default();
        let mut m = test_map();
        let mut settings = Settings::new();
        // Stored far off the frame: clamped back onto it.
        settings.insert("x".into(), "9999".into());
        settings.insert("y".into(), "-50".into());
        m.init(&settings);
        m.draw(&mut ctx, &snap);
        let side = m.panel.2;
        assert_eq!(m.panel, (800 - side, 0, side));

        // A press on the panel is consumed and grabs it; the moves follow; the release writes x / y.
        let (px, py) = (m.panel.0, m.panel.1);
        assert_eq!(m.input(InputEvent::Click { x: px + 40, y: py + 40, right: false }), InputResult::CONSUMED);
        assert_eq!(m.input(InputEvent::MouseMove { x: 1000, y: -100, left: true }), InputResult::CONSUMED);
        assert_eq!(m.input(InputEvent::Release { x: 1000, y: -100 }), InputResult::CONSUMED);
        m.draw(&mut ctx, &snap);
        assert_eq!((m.panel.0, m.panel.1), (800 - side, 0), "the live drag is clamped inside the frame");
        let w = m.settings_writes();
        assert_eq!(w, vec![("x".to_string(), (800 - side).to_string()), ("y".to_string(), "0".to_string())]);
        assert!(m.settings_writes().is_empty(), "a write is only reported once");
        let restored: Settings = w.into_iter().collect();
        m.init(&restored);
        m.draw(&mut ctx, &snap);
        assert_eq!((m.panel.0, m.panel.1), (800 - side, 0), "the persisted place survives reinitialisation");
    }

    #[test]
    fn a_press_and_release_without_a_move_centres_the_street_view() {
        let snap = street_snap((50, 60));
        let mut ctx = MockCtx::default();
        let mut m = test_map();
        m.init(&Settings::new());
        m.draw(&mut ctx, &snap);
        let (px, py, side) = m.panel;
        let cell = 2;
        // Five tiles right and three down of the panel's centre: tile (50 + 5, 60 + 3).
        let (x, y) = (px + side / 2 + 5 * cell, py + side / 2 + 3 * cell);
        assert_eq!(m.input(InputEvent::Click { x, y, right: false }), InputResult::CONSUMED);
        let r = m.input(InputEvent::Release { x, y });
        assert_eq!(r, InputResult::request(Request::Recentre { x: 55, y: 63 }));
        assert!(m.settings_writes().is_empty(), "a click moves nothing and writes nothing");
        // A press outside the panel is declined: the street keeps it.
        assert_eq!(m.input(InputEvent::Click { x: 700, y: 300, right: false }), InputResult::NONE);
        assert_eq!(m.input(InputEvent::MouseMove { x: 1, y: 1, left: true }), InputResult::NONE, "no drag without a press");
        assert_eq!(m.input(InputEvent::Release { x: 1, y: 1 }), InputResult::NONE);
    }

    #[test]
    fn the_size_setting_and_scale_set_the_panel_side() {
        let snap = street_snap((5, 5));
        let mut ctx = MockCtx::default();
        for (size, scale, side) in [("small", "1", (2 * 23 + 1)), ("medium", "2", (2 * 31 + 1) * 2), ("large", "3", (2 * 47 + 1) * 3)] {
            let mut m = test_map();
            let mut settings = Settings::new();
            settings.insert("size".into(), size.into());
            settings.insert("scale".into(), scale.into());
            m.init(&settings);
            m.draw(&mut ctx, &snap);
            assert_eq!(m.panel.2, side, "{size} at {scale} px a tile");
        }
    }

    #[test]
    fn the_panel_is_invisible_outside_the_views_it_draws_in() {
        let mut m = Minimap { scale: 2, size: PanelSize::Medium, corner: Corner::BottomLeft, pos: None, drag: None, panel: (0, 0, 0), max_pos: (0, 0), shown: false, centre: (0, 0), writes: Vec::new() };
        let mut ctx = MockCtx::default();
        m.draw(&mut ctx, &street_snap((5, 5)));
        let (px, py) = (m.panel.0, m.panel.1);
        assert!(m.hit(px + 2, py + 2));
        let mut org = WorldSnapshot::default();
        org.view = ViewKind::Organiser;
        m.draw(&mut ctx, &org);
        assert_eq!(m.input(InputEvent::Click { x: px + 2, y: py + 2, right: false }), InputResult::NONE, "not drawn: not clickable");
    }

    fn test_map() -> Minimap {
        Minimap { scale: 2, size: PanelSize::Medium, corner: Corner::BottomLeft, pos: None, drag: None, panel: (0, 0, 0), max_pos: (0, 0), shown: false, centre: (0, 0), writes: Vec::new() }
    }

    #[derive(Default)]
    struct MockCtx {
        calls: Vec<String>,
    }
    impl DrawContext for MockCtx {
        fn width(&self) -> i32 {
            800
        }
        fn height(&self) -> i32 {
            600
        }
        fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, _c: u32) {
            self.calls.push(format!("fill {x},{y} {w}x{h}"));
        }
        fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, _c: u32) {
            self.calls.push(format!("rect {x},{y} {w}x{h}"));
        }
        fn text(&mut self, x: i32, y: i32, s: &str) -> i32 {
            self.calls.push(format!("text {x},{y} {s}"));
            x
        }
        fn text_width(&self, _s: &str) -> i32 {
            0
        }
    }
}
