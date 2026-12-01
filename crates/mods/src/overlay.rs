// SPDX-License-Identifier: GPL-3.0-or-later
//! The overlay API: the [`Mod`] trait, the immutable [`WorldSnapshot`], the draw-only [`DrawContext`],
//! and the input / request types. Everything a mod can touch is in here; there is no path to the sim,
//! saves, the clock or the random state. Settings reach a mod only as the copied per-profile map handed
//! to [`Mod::init`].

use std::collections::BTreeMap;
use std::sync::Arc;

/// What the game is showing when the snapshot was built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewKind {
    /// No view (e.g. a snapshot taken before the window opened).
    #[default]
    None,
    Street,
    Rooftop,
    Plan,
    Organiser,
}

/// The street camera carried into the snapshot (the minimap centres on it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreetCam {
    /// The map tile at the view's centre.
    pub centre_tile: (i32, i32),
    /// The street zoom in quarters (4 = 1x; see `game::edition`'s street-zoom levels).
    pub zoom_quarters: i32,
    /// The pointer in the street client's pixels (`None` when it is not over the client): the street-camera mod's
    /// edge scrolling reads it.
    pub pointer: Option<(i32, i32)>,
    /// The street client's size in pixels.
    pub client: (i32, i32),
}

/// Which corner a mod's panel asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// The panel a mod draws: its size and the corner it prefers. The host hands out non-overlapping places
/// ([`PanelRect`]s, `WorldSnapshot::panels`) with the stacking rule in `mods::layout`, so two panels of the pack can
/// never cover each other; a mod that returns `None` draws no panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelSpec {
    pub w: i32,
    pub h: i32,
    pub corner: PanelCorner,
}

/// Where the host put one mod panel for this frame (frame pixels), keyed by the mod's registry id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelRect {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl PanelRect {
    /// Whether the two panels share a pixel.
    pub fn overlaps(&self, o: &PanelRect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

/// One recent in-game event, copied from the message log the game already keeps (`sim::message_log`): its running
/// number, the week it arrived, its kind and the log's own text (built from the install's `ReportMessages` at run
/// time - this crate never keeps game text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventLine {
    /// The log's running number (`LogMessage::id`).
    pub id: u32,
    /// The game week the event arrived in.
    pub week: u32,
    /// The message kind (`sim::message_log` kinds: raids, arrests, deaths, sightings, order reports).
    pub kind: u8,
    /// One line of text: the log's message with its line breaks flattened (the panel draws it as one row).
    pub text: String,
}

/// The City Plan camera carried into the snapshot (the plan minimap centres on it).
///
/// Built by the `game` crate from the plan view's own copied scroll rectangle (`plan::View`: `sx`, `sy`,
/// `w`, `h`): one plan pixel is 1/6.4 of a map tile (a 5-tile block is 32 plan pixels), so the centre
/// tile is `(sx + w / 2) * 5 / 32` and the visible width / height in tiles is `w * 5 / 32`. No map
/// asset, no table value: the same structural numbers the plan view draws from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanCam {
    /// The map tile at the plan view's centre.
    pub centre_tile: (i32, i32),
    /// The plan view's visible size, in map tiles (rounded up; at least 1).
    pub view_tiles: (i32, i32),
}

/// The `+0x84` selection-marker bits (12..16) that the street view's selection writes.
///
/// The street view keeps its click selection in two places that its own `toggle` / `clear` keep in step:
/// the front-end list (`game::street_orders::Orders::sel`, carried as [`WorldSnapshot::selected_ids`])
/// and these bits of each hood's `+0x84` flags word (carried in [`ActorSnapshot::flags`]). A mod reads
/// both; it never writes either (no write path exists in this API).
pub const SELECTION_BITS: u32 = 0x1F_000;

/// Whether an actor's `+0x84` word carries a selection marker bit.
pub fn is_selected(flags: u32) -> bool {
    flags & SELECTION_BITS != 0
}

/// The gang index in an actor's `+0x84` word (bits 0..4; 0xF = none / for hire).
pub fn gang_of(flags: u32) -> u8 {
    (flags & 0x1F) as u8
}

/// A copied, immutable street actor. Mirrors `game::street::Drawable`
/// (docs/mods-person-data.md §1): position, kind/class, facing, frame, action, animation, life bits,
/// game id, the `+0x84` flags word, the seen-by-gang bytes, the order marker and the marker-passenger
/// id. No mutable sim state; no name or health (not carried — see the inventory); the hood's weapon is
/// carried (a decoded field).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorSnapshot {
    /// The game id the game's own windows show (`game::street::Drawable::f40`, object `+0x40`).
    pub id: u32,
    /// The sim's object id (`game::street::Thing::Obj`): the key the street view's own selection and its
    /// person hit test use, so [`WorldSnapshot::selected_ids`] and [`WorldSnapshot::hover_id`] join on it.
    pub obj_id: u32,
    /// Class / type byte.
    pub class: u8,
    /// Tile position and sub-tile.
    pub x: i16,
    pub y: i16,
    pub sub_x: u8,
    pub sub_y: u8,
    /// Sprite look / type.
    pub look: u16,
    /// Facing (and the second facing used in the flipped view).
    pub facing: u8,
    pub facing2: u8,
    /// Animation frame and action byte.
    pub frame: u8,
    pub action: u8,
    /// People animation.
    pub anim: u8,
    /// Life state (bits 27..29 of `+0x24`; 0 = alive).
    pub life: u8,
    /// The `+0x84` flags word (gang bits 0..4, wanted, arrested, selection bits 12..16; see
    /// [`SELECTION_BITS`]).
    pub flags: u32,
    /// "Gang g can see me" bytes.
    pub seen: [u8; 4],
    /// The anim-11 order marker.
    pub order_mark: bool,
    /// The current weapon of a hood (classes 0x1C / 0x1D / 0x1F; `sim::combat::kind` values, 0 = none).
    /// Carried and decoded by the sim (see docs/mods-person-data.md); not a guessed value.
    pub weapon: u8,
    /// The person's own head goal kind (his order's goal list head, `+5`; `None`: no order or no goal).
    pub goal_kind: Option<u8>,
    /// A close fight at the head (goal kind 13): the fight health, bits 10–13 of the fight goal's `+0x10`
    /// (0..15; a fight goal is created with 15 and the defender's reaction `Melee_receive` 0x465C20 lowers
    /// it). `None`: not in a fight — the original has **no health outside a fight** (docs/systems/combat.md).
    pub fight_health: Option<u8>,
    /// The fight's stance, bits 14–15 of the fight goal's `+0x10` (0 standing, 1 hit, 2 down, 3). Only
    /// meaningful when [`Self::fight_health`] is `Some`.
    pub fight_stance: u8,
    /// The marker passenger's id of a car / truck.
    pub rider_id: Option<u32>,
    /// Projectile height (class 5 only).
    pub height: u8,
    pub is_vehicle: bool,
    pub is_train: bool,
}

/// A copied, display-safe map grid: the tile kind and street-kind bytes the street drawing already uses
/// (from `sim::map::Map`). Structural map data, not game assets or table values.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TileGrid {
    pub w: i32,
    pub h: i32,
    /// `Map::tiles` kind byte per tile (row by row, `y * w + x`).
    pub kind: Vec<u8>,
    /// `Map::tiles` street-kind byte per tile.
    pub street_kind: Vec<u8>,
}

/// The street drawing's own tile classification (`game::street::tile_items`), reproduced here on the
/// copied grid so the minimap can draw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileClass {
    None,
    Street,
    Building,
    Other,
}

impl TileGrid {
    pub fn get(&self, x: i32, y: i32) -> Option<(u8, u8)> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            Some((self.kind[i], self.street_kind[i]))
        } else {
            None
        }
    }

    /// kind 0 with street_kind < 0x38 = street; kind 0 or 1..=13 = building; else other.
    pub fn classify(&self, x: i32, y: i32) -> TileClass {
        match self.get(x, y) {
            None => TileClass::None,
            Some((k, sk)) if k == 0 && sk < 0x38 => TileClass::Street,
            Some((k, _)) if k == 0 || (1..=13).contains(&k) => TileClass::Building,
            Some(_) => TileClass::Other,
        }
    }
}

/// A selected business/place, copied from the view's selection and read-only world fields.
/// The full original window remains available for its actions through the HUD's Details button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessSnapshot {
    pub title: String,
    pub tile: (i32, i32),
    pub kind: u8,
    pub status: String,
}

/// Economy and turf values copied for the player's gang from fields already held by the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EconomySnapshot {
    /// Cash (`Gang +0x514`, interpreted as the game's signed 32-bit balance).
    pub cash: i32,
    /// This week's legal, illegal and other income total (`Gang +0x4F0..+0x4F8`).
    pub income: i32,
    /// Number of claimed blocks in the gang's territory bit grid (`Gang +0x54C`).
    pub territory_blocks: u32,
    /// Gang FBI suspicion (`Gang boss +0x7C`), commonly called heat.
    pub heat: u16,
}

/// The immutable world snapshot: built by the `game` crate only when at least one mod is enabled.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorldSnapshot {
    pub week: u32,
    pub view: ViewKind,
    /// The player's gang index (an index; the mod maps it to its own presentation colours).
    pub player_gang: u8,
    /// The street view's click-selection (front-end state, `game::street_orders::Orders::sel`), as the sim's
    /// object ids: join on [`ActorSnapshot::obj_id`]. The same hoods carry [`SELECTION_BITS`] in their `flags`;
    /// see [`WorldSnapshot::selected_flags`].
    pub selected_ids: Vec<u32>,
    /// The current map selection, if it is a person; resolved in the bridge without letting mods mutate it.
    pub focus_id: Option<u32>,
    pub focus_name: Option<String>,
    /// The original person's status line (the same text as the floating window).
    pub focus_status: Option<String>,
    /// A living hood with a valid map position: the only kind the optional HUD can follow.
    /// It need not be visible in the current camera.
    pub focus_hood: bool,
    /// The original tagged person's Cancel Order / Wait-Continue / Get out of Vehicle states.
    /// 0 = available, 1 = Continue lit, 2 = disabled; copied from `person_popup::strip_states`.
    pub person_controls: Option<[u8; 3]>,
    pub business: Option<BusinessSnapshot>,
    /// Optional copied economy/turf values for the player's gang.
    pub economy: Option<EconomySnapshot>,
    /// The person the bottom HUD is following, when enabled (a camera-only state, not saved to the world).
    pub follow_id: Option<u32>,
    /// Original street order column's six button states, when its controls are docked in the HUD.
    pub order_buttons: Option<[u8; 6]>,
    /// Space occupied by the optional bottom HUD: other overlays can avoid obscuring it.
    pub reserved_bottom: i32,
    /// The object id the street view's own person hit test (0x5C6010) finds under the cursor, when the street
    /// view is shown: join on [`ActorSnapshot::obj_id`]. Read by the unit-info mod; never written by a mod.
    pub hover_id: Option<u32>,
    pub street: Option<StreetCam>,
    /// The street client's visible extent in map tiles, rounded out to include every partial tile.
    /// Optional display data: absent when the bridge did not build a street view.
    pub street_view_tiles: Option<(i32, i32)>,
    /// The City Plan camera when [`ViewKind::Plan`].
    pub plan: Option<PlanCam>,
    pub actors: Vec<ActorSnapshot>,
    pub tiles: TileGrid,
    /// The places of the enabled mods' panels for this frame (the stacking rule, `mods::layout`): each panel mod
    /// draws at its own rect here, so no two panels overlap and none leaves the frame.
    pub panels: Vec<PanelRect>,
    /// The player's recent events, oldest first, copied from the message log only when a mod that reads them is
    /// enabled (the event-log mod): empty otherwise, so a vanilla run copies nothing.
    pub events: Vec<EventLine>,
    /// Keyboard shortcuts declared by enabled mods and the game host.
    pub hotkeys: Vec<Hotkey>,
    /// The install's own weapon labels, indexed by the hood's weapon kind (`sim::combat::kind` values;
    /// the `game` crate reads them from the player's table text at run time and maps each kind to the
    /// table row its shots use). `None` when the install's text was not available; see
    /// [`WorldSnapshot::weapon_label`] for the fallback.
    pub weapon_labels: Option<Arc<Vec<Option<String>>>>,
}

impl WorldSnapshot {
    /// The place the host gave the panel of the mod with `id` ([`WorldSnapshot::panels`]).
    pub fn panel(&self, id: &str) -> Option<&PanelRect> {
        self.panels.iter().find(|p| p.id == id)
    }

    /// The hovered actor, when it is carried in this snapshot (joined on the object id).
    pub fn hovered(&self) -> Option<&ActorSnapshot> {
        let id = self.hover_id?;
        self.actors.iter().find(|a| a.obj_id == id)
    }

    /// The fight health of an actor as `"n / 15"` for the mod's own wording, or `None` when he is not in a
    /// fight (the original has no health outside one).
    pub fn fight_health_text(a: &ActorSnapshot) -> Option<String> {
        a.fight_health.map(|h| format!("{h} / 15"))
    }

    /// Whether an actor is marked selected in its own `+0x84` word (the original's join).
    pub fn selected_flags(&self, a: &ActorSnapshot) -> bool {
        is_selected(a.flags)
    }

    /// The label of a hood's weapon kind: the install's own text when the table text named the row the
    /// shots use, else the mod layer's own fallback wording (`"weapon #n"`, or `"no weapon"` for kind 0).
    pub fn weapon_label(&self, kind: u8) -> String {
        if kind == 0 {
            return "no weapon".to_string();
        }
        if let Some(t) = &self.weapon_labels {
            if let Some(Some(label)) = t.get(usize::from(kind)) {
                return label.clone();
            }
        }
        format!("weapon #{kind}")
    }
}

/// The per-id settings map carried by a profile entry.
pub type Settings = BTreeMap<String, String>;

/// A declared keyboard shortcut and its concise help text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey { pub keys: &'static str, pub description: &'static str }

/// A draw-only renderer over the game's frame buffer. Text, text width and shapes only: no texture or
/// asset access to the game folder, no simulation, save or random access.
pub trait DrawContext {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, colour: u32);
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, colour: u32);
    /// Draws text at (x, y) and returns the pen x after it.
    fn text(&mut self, x: i32, y: i32, s: &str) -> i32;
    /// Explicit ink for overlays needing high contrast; older mods keep their usual text colour.
    fn text_colored(&mut self, x: i32, y: i32, s: &str, _rgb: u32) -> i32 { self.text(x, y, s) }
    fn text_width(&self, s: &str) -> i32;
}

/// An immutable input event (edge-triggered, like the rest of the game loop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    Key { vk: u32, ctrl: bool, repeat: bool },
    Click { x: i32, y: i32, right: bool },
    /// The pointer moved, with whether the left button is held: a mod that took the press follows it (the
    /// minimap moves with it) and drops the drag when the button came up outside the window.
    MouseMove { x: i32, y: i32, left: bool },
    /// The left button was released at a frame point (the mod that took the press gets it).
    Release { x: i32, y: i32 },
    /// A mouse-wheel turn at a frame point, `delta` in the platform's units (120 = one notch; the game
    /// accumulates finer wheels). Delivered only when a mod asks for the wheel ([`Mod::wants_wheel`]),
    /// or in the Fan edition, whose street view zooms with it.
    Wheel { x: i32, y: i32, delta: i32 },
    /// The middle button pressed (`held`), moved or released at a frame point (`WM_MBUTTONDOWN` / the move while it
    /// is held / `WM_MBUTTONUP`). Only the street-camera mod reads it; the original has no middle-button use.
    MiddleDrag { x: i32, y: i32, held: bool },
}

/// An existing game command or a view-only HUD command. The app validates and dispatches it
/// through its command path; mods never create orders or bypass target validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    FitView,
    ZoomIn,
    ZoomOut,
    OpenOrders,
    OpenGang,
    BeginWeek,
    Confirm,
    Cancel,
    Back,
    /// Centre the street view's camera on map tile (x, y): the view's own `centre_on_tile` camera path, a
    /// pure view change (no order, no selection, nothing in the world).
    Recentre { x: i32, y: i32 },
    /// Toggle the HUD's camera follow on the focused/selected character (no sim or order changes).
    ToggleFollow,
    /// Open the game's original person/business popup explicitly for its full controls.
    OpenDetails,
    /// One of the original street column's Kill..Cancel buttons, dispatched through `press_column`.
    OrderButton(u8),
    /// The tagged person's Cancel Order / Wait-Continue / Get out of Vehicle, validated against the
    /// current selection and dispatched through the existing person-window message path.
    PersonControl(u8),
    /// Move the street camera by (dx, dy) map pixels, through the view's own scroll path (`Street::scroll`: the
    /// centre is clamped to the map and x rounded to a multiple of 4). A pure view change: no order, no selection,
    /// nothing in the world. Used by the street-camera mod (docs/mods-api.md).
    PanCamera { dx: i32, dy: i32 },
    /// Copy the save being replaced into the same Saved Games directory, rotating `generations` copies.
    BackupPreviousSave { generations: u8 },
}

/// Host lifecycle events. The host performs filesystem operations; mods only request them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostEvent { BeforeSave }

/// What a mod did with an input event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InputResult {
    /// The mod took the event: the game loop must not process it too.
    pub consumed: bool,
    /// An existing command to run (at most one per event).
    pub request: Option<Request>,
}

impl InputResult {
    /// The mod declined the event.
    pub const NONE: InputResult = InputResult { consumed: false, request: None };

    /// The mod took the event and asks for nothing.
    pub const CONSUMED: InputResult = InputResult { consumed: true, request: None };

    /// The mod asks for an existing command (and takes the event).
    pub fn request(r: Request) -> InputResult {
        InputResult { consumed: true, request: Some(r) }
    }
}

/// A mod: constructed and initialised only when enabled, called once per input event (the first mod that
/// consumes it wins) and once per frame after the regular UI, before presentation.
pub trait Mod {
    /// Called once when the mod is enabled, after construction, in profile order, with the settings of its
    /// profile entry (an empty map when the entry has none).
    fn init(&mut self, _settings: &Settings) {}
    /// An immutable input event; consume it and/or ask for an existing command, or decline it.
    fn input(&mut self, _e: InputEvent) -> InputResult {
        InputResult::NONE
    }
    /// One draw call after the regular game UI and before presentation.
    fn draw(&mut self, _ctx: &mut dyn DrawContext, _snap: &WorldSnapshot) {}
    /// The panel this mod draws (its size and preferred corner), or `None` for a mod without one. The host stacks
    /// the enabled mods' panels per corner (`mods::layout`) and hands each its place in
    /// [`WorldSnapshot::panels`], so the pack never overlaps itself.
    fn panel(&self) -> Option<PanelSpec> {
        None
    }
    /// At most one view-only request per frame, from the copied snapshot alone (after [`Mod::draw`]): the
    /// street-camera mod's edge scrolling is the one control that needs the pointer every frame. The host calls this
    /// only for enabled mods, so a disabled mod costs nothing.
    fn frame_request(&mut self, _snap: &WorldSnapshot) -> Option<Request> {
        None
    }
    /// Whether this mod wants mouse-wheel events. The game asks for wheel input only when the Fan edition
    /// already does, or when an enabled mod wants it (so a vanilla run reads no wheel, as the original).
    fn wants_wheel(&self) -> bool {
        false
    }
    /// Whether this mod is showing a modal overlay: the game swallows clicks and characters while it is
    /// open (the manager screen does this outside the mod list).
    fn is_modal(&self) -> bool {
        false
    }
    /// Settings this mod wants written to its own profile entry after what it just did (key, value): the
    /// manager persists them and re-initialises the mods, so a mod that returns one must be ready to be
    /// rebuilt (the minimap's dragged place is remembered this way).
    fn settings_writes(&mut self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Shortcuts this enabled mod declares for the hotkey-help overlay.
    fn hotkeys(&self) -> &'static [Hotkey] { &[] }
    /// Handle an additive host lifecycle event and optionally request a host operation.
    fn event(&mut self, _event: HostEvent) -> Option<Request> { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(flags: u32) -> ActorSnapshot {
        ActorSnapshot {
            id: 1,
            obj_id: 1,
            class: 0x1C,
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
            weapon: 1,
            goal_kind: None,
            fight_health: None,
            fight_stance: 0,
            rider_id: None,
            height: 0,
            is_vehicle: false,
            is_train: false,
        }
    }

    #[test]
    fn selection_bits_and_gang_read_the_flags_word() {
        assert!(!is_selected(0));
        assert!(!is_selected(0xF_0000 & !SELECTION_BITS));
        assert!(is_selected(SELECTION_BITS));
        assert!(is_selected(0x1_0000 | 0x3));
        assert_eq!(gang_of(0x1_0003), 3);
        assert_eq!(gang_of(0xF), 0xF);
        let a = actor(SELECTION_BITS | 2);
        assert!(is_selected(a.flags));
    }

    #[test]
    fn weapon_label_falls_back_to_a_plain_number() {
        let s = WorldSnapshot::default();
        assert_eq!(s.weapon_label(0), "no weapon");
        assert_eq!(s.weapon_label(1), "weapon #1");
        assert_eq!(s.weapon_label(12), "weapon #12");

        // With a table: the copied install text wins, gap rows fall back.
        let mut s = WorldSnapshot::default();
        s.weapon_labels = Some(Arc::new(vec![None, Some("row one".to_string())]));
        assert_eq!(s.weapon_label(1), "row one");
        assert_eq!(s.weapon_label(2), "weapon #2");
        assert_eq!(s.weapon_label(0), "no weapon");
    }
}
